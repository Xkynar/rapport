use rusqlite::{params, OptionalExtension, Row};

use crate::error::{opt, required};
use crate::{fts, Error, Person, PersonDetail, PersonInput, PersonRef, Result, Vault};

/// A person's headline: the role in their home unit (current, employee
/// first, the most specific unit first), else the title stored on the person
/// (vaults from before roles moved to units, or people in no unit).
pub(crate) const HEADLINE: &str = "coalesce((SELECT m.role FROM memberships m JOIN org_units o ON o.id = m.org_unit_id
      WHERE m.person_id = people.id AND m.until IS NULL AND coalesce(m.role, '') != ''
      ORDER BY m.kind != 'employee', CASE o.kind WHEN 'team' THEN 0 WHEN 'department' THEN 1 ELSE 2 END, o.id
      LIMIT 1), people.title)";

const COLS: &str = "id, name, {HEADLINE}, email, phone, location, notes, is_me, created_at, updated_at,\n    EXISTS (SELECT 1 FROM person_photos ph WHERE ph.person_id = people.id)";

fn cols() -> String {
    COLS.replace("{HEADLINE}", HEADLINE)
}

pub(crate) fn person_from_row(r: &Row<'_>) -> rusqlite::Result<Person> {
    Ok(Person {
        id: r.get(0)?,
        name: r.get(1)?,
        title: r.get(2)?,
        email: r.get(3)?,
        phone: r.get(4)?,
        location: r.get(5)?,
        notes: r.get(6)?,
        is_me: r.get(7)?,
        created_at: r.get(8)?,
        updated_at: r.get(9)?,
        has_photo: r.get(10)?,
    })
}

impl Vault {
    pub fn create_person(&self, input: &PersonInput) -> Result<Person> {
        let name = required("name", &input.name)?;
        let tx = self.tx()?;
        tx.execute(
            "INSERT INTO people (name, title, email, phone, location, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                name,
                opt(&input.title),
                opt(&input.email),
                opt(&input.phone),
                opt(&input.location),
                input.notes
            ],
        )?;
        let id = tx.last_insert_rowid();
        fts::reindex_person(&tx, id)?;
        tx.commit()?;
        self.get_person(id)
    }

    pub fn update_person(&self, id: i64, input: &PersonInput) -> Result<Person> {
        let name = required("name", &input.name)?;
        let tx = self.tx()?;
        let n = tx.execute(
            // Roles live on unit memberships now: a missing title leaves the
            // stored one alone, an empty one clears it.
            "UPDATE people SET name = ?2, title = CASE WHEN ?3 IS NULL THEN title ELSE nullif(trim(?3), '') END,
                    email = ?4, phone = ?5, location = ?6, notes = ?7,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
              WHERE id = ?1",
            params![id, name, input.title, opt(&input.email), opt(&input.phone), opt(&input.location), input.notes],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("person {id}")));
        }
        fts::reindex_person(&tx, id)?;
        tx.commit()?;
        self.get_person(id)
    }

    /// Deletes a person and everything attached to them (memberships, skills,
    /// relationships in both directions, interactions).
    pub fn delete_person(&self, id: i64) -> Result<()> {
        let tx = self.tx()?;
        let n = tx.execute("DELETE FROM people WHERE id = ?1", [id])?;
        if n == 0 {
            return Err(Error::NotFound(format!("person {id}")));
        }
        tx.execute("DELETE FROM people_fts WHERE rowid = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_person(&self, id: i64) -> Result<Person> {
        self.conn()
            .query_row(
                &format!("SELECT {} FROM people WHERE id = ?1", cols()),
                [id],
                person_from_row,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("person {id}")))
    }

    /// All people, alphabetically.
    pub fn list_people(&self) -> Result<Vec<Person>> {
        let mut stmt = self.conn().prepare(&format!(
            "SELECT {} FROM people ORDER BY name COLLATE NOCASE, id",
            cols()
        ))?;
        let rows = stmt.query_map([], person_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Marks `id` as "me" (and un-marks anyone else).
    pub fn set_me(&self, id: i64) -> Result<()> {
        self.get_person(id)?;
        let tx = self.tx()?;
        tx.execute("UPDATE people SET is_me = 0 WHERE is_me = 1", [])?;
        tx.execute("UPDATE people SET is_me = 1 WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn me(&self) -> Result<Option<Person>> {
        Ok(self
            .conn()
            .query_row(
                &format!("SELECT {} FROM people WHERE is_me = 1", cols()),
                [],
                person_from_row,
            )
            .optional()?)
    }

    pub(crate) fn me_id(&self) -> Result<Option<i64>> {
        Ok(self
            .conn()
            .query_row("SELECT id FROM people WHERE is_me = 1", [], |r| r.get(0))
            .optional()?)
    }

    pub(crate) fn person_ref(&self, id: i64) -> Result<PersonRef> {
        self.conn()
            .query_row("SELECT id, name FROM people WHERE id = ?1", [id], |r| {
                Ok(PersonRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("person {id}")))
    }

    pub fn person_detail(&self, id: i64) -> Result<PersonDetail> {
        Ok(PersonDetail {
            person: self.get_person(id)?,
            memberships: self.person_memberships(id)?,
            projects: self.person_projects(id)?,
            topics: self.person_topics(id)?,
            relationships: self.relationships_of(id)?,
            interactions: self.list_interactions(id)?,
            personal: self.personal(id)?,
        })
    }
}
