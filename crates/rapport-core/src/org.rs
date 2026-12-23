use rusqlite::{params, OptionalExtension, Row};

use crate::error::{check_period, opt_month};
use crate::error::{invalid, required};
use crate::{
    fts, Error, Member, Membership, MembershipKind, OrgUnit, OrgUnitInput, PersonRef, Result, Vault,
};

/// Columns read by [`org_from_row`], for a table aliased `o`.
pub(crate) const ORG_COLS: &str =
    "o.id, o.name, o.kind, o.parent_id, o.notes, o.alias, o.description, o.location, o.link, o.color";
/// Number of columns in [`ORG_COLS`].
pub(crate) const ORG_COL_COUNT: usize = 10;

pub(crate) fn org_from_row(r: &Row<'_>, at: usize) -> rusqlite::Result<OrgUnit> {
    Ok(OrgUnit {
        id: r.get(at)?,
        name: r.get(at + 1)?,
        kind: r.get(at + 2)?,
        parent_id: r.get(at + 3)?,
        notes: r.get(at + 4)?,
        alias: r.get(at + 5)?,
        description: r.get(at + 6)?,
        location: r.get(at + 7)?,
        link: r.get(at + 8)?,
        color: r.get(at + 9)?,
    })
}

/// Trims the free-text fields and checks the colour.
fn clean(input: &OrgUnitInput) -> Result<OrgUnitInput> {
    let color = input.color.trim().to_ascii_lowercase();
    let ok = color.is_empty()
        || (color.len() == 7
            && color.starts_with('#')
            && color[1..].chars().all(|c| c.is_ascii_hexdigit()));
    if !ok {
        return invalid("colour must look like #3fa7ff");
    }
    Ok(OrgUnitInput {
        name: required("name", &input.name)?,
        kind: input.kind,
        parent_id: input.parent_id,
        notes: input.notes.clone(),
        alias: input.alias.trim().to_string(),
        description: input.description.trim().to_string(),
        location: input.location.trim().to_string(),
        link: input.link.trim().to_string(),
        color,
    })
}

const MEMBERS_OF: &str = "SELECT person_id FROM memberships WHERE org_unit_id = ?1";

impl Vault {
    pub fn create_org_unit(&self, input: &OrgUnitInput) -> Result<OrgUnit> {
        let i = clean(input)?;
        if let Some(p) = i.parent_id {
            self.get_org_unit(p)?;
        }
        self.conn().execute(
            "INSERT INTO org_units (name, kind, parent_id, notes, alias, description, location, link, color)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![i.name, i.kind, i.parent_id, i.notes, i.alias, i.description, i.location, i.link, i.color],
        )?;
        self.get_org_unit(self.conn().last_insert_rowid())
    }

    pub fn update_org_unit(&self, id: i64, input: &OrgUnitInput) -> Result<OrgUnit> {
        let i = clean(input)?;
        self.get_org_unit(id)?;
        if let Some(parent) = i.parent_id {
            // Walk up from the new parent; reaching `id` would create a cycle.
            let mut cur = Some(parent);
            while let Some(c) = cur {
                if c == id {
                    return invalid("an org unit cannot be nested inside itself");
                }
                cur = self.get_org_unit(c)?.parent_id;
            }
        }
        let tx = self.tx()?;
        tx.execute(
            "UPDATE org_units SET name = ?2, kind = ?3, parent_id = ?4, notes = ?5, alias = ?6,
                    description = ?7, location = ?8, link = ?9, color = ?10
              WHERE id = ?1",
            params![
                id,
                i.name,
                i.kind,
                i.parent_id,
                i.notes,
                i.alias,
                i.description,
                i.location,
                i.link,
                i.color
            ],
        )?;
        fts::reindex_many(&tx, &fts::ids(&tx, MEMBERS_OF, id)?)?;
        tx.commit()?;
        self.get_org_unit(id)
    }

    /// Deletes the unit; its sub-units become top-level.
    pub fn delete_org_unit(&self, id: i64) -> Result<()> {
        let tx = self.tx()?;
        let members = fts::ids(&tx, MEMBERS_OF, id)?;
        if tx.execute("DELETE FROM org_units WHERE id = ?1", [id])? == 0 {
            return Err(Error::NotFound(format!("org unit {id}")));
        }
        fts::reindex_many(&tx, &members)?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_org_unit(&self, id: i64) -> Result<OrgUnit> {
        self.conn()
            .query_row(
                &format!("SELECT {ORG_COLS} FROM org_units o WHERE o.id = ?1"),
                [id],
                |r| org_from_row(r, 0),
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("org unit {id}")))
    }

    pub fn list_org_units(&self) -> Result<Vec<OrgUnit>> {
        let mut stmt = self.conn().prepare(&format!(
            "SELECT {ORG_COLS} FROM org_units o ORDER BY o.name COLLATE NOCASE, o.id"
        ))?;
        let rows = stmt.query_map([], |r| org_from_row(r, 0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds a current membership as an employee, or updates the role if it
    /// already exists (keeping its kind). Re-adding a past member makes them
    /// a current member again.
    pub fn add_membership(
        &self,
        person_id: i64,
        org_unit_id: i64,
        role: Option<String>,
    ) -> Result<()> {
        self.add_membership_as(person_id, org_unit_id, role, None)
    }

    /// Like [`Vault::add_membership`], also setting how they belong to the
    /// unit (`None` keeps an existing kind, or `employee` for a new one).
    pub fn add_membership_as(
        &self,
        person_id: i64,
        org_unit_id: i64,
        role: Option<String>,
        kind: Option<MembershipKind>,
    ) -> Result<()> {
        self.get_person(person_id)?;
        self.get_org_unit(org_unit_id)?;
        let role = self.canonical_role(&role)?;
        let tx = self.tx()?;
        // A different role on a current membership is a role change.
        if let Some(prev) = crate::history::current_role(
            &tx,
            "SELECT role FROM memberships WHERE person_id = ?1 AND org_unit_id = ?2 AND until IS NULL",
            person_id,
            org_unit_id,
        )? {
            crate::history::note_role_change(&tx, person_id, Some(org_unit_id), None, prev.as_deref(), role.as_deref())?;
        }
        tx.execute(
            "INSERT INTO memberships (person_id, org_unit_id, role, kind)
             VALUES (?1, ?2, ?3, coalesce(?4, 'employee'))
             ON CONFLICT (person_id, org_unit_id) DO UPDATE
                SET role = excluded.role, until = NULL, kind = coalesce(?4, kind)",
            params![person_id, org_unit_id, role, kind],
        )?;
        fts::reindex_person(&tx, person_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Changes how someone belongs to a unit (employee / external / contractor).
    pub fn set_membership_kind(
        &self,
        person_id: i64,
        org_unit_id: i64,
        kind: MembershipKind,
    ) -> Result<()> {
        let n = self.conn().execute(
            "UPDATE memberships SET kind = ?3 WHERE person_id = ?1 AND org_unit_id = ?2",
            params![person_id, org_unit_id, kind],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!(
                "membership of person {person_id} in unit {org_unit_id}"
            )));
        }
        Ok(())
    }

    /// Sets when someone joined and left a unit. `until` set = past member.
    pub fn set_membership_period(
        &self,
        person_id: i64,
        org_unit_id: i64,
        since: Option<&str>,
        until: Option<&str>,
    ) -> Result<()> {
        let since = opt_month("joined", since)?;
        let until = opt_month("left", until)?;
        check_period(&since, &until)?;
        let n = self.conn().execute(
            "UPDATE memberships SET since = ?3, until = ?4 WHERE person_id = ?1 AND org_unit_id = ?2",
            params![person_id, org_unit_id, since, until],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!(
                "membership of person {person_id} in unit {org_unit_id}"
            )));
        }
        Ok(())
    }

    /// Marks a membership as ended (the person left on `until`), keeping it as history.
    pub fn end_membership(&self, person_id: i64, org_unit_id: i64, until: &str) -> Result<()> {
        let since: Option<String> = self
            .conn()
            .query_row(
                "SELECT since FROM memberships WHERE person_id = ?1 AND org_unit_id = ?2",
                [person_id, org_unit_id],
                |r| r.get(0),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Error::NotFound(format!(
                    "membership of person {person_id} in unit {org_unit_id}"
                )),
                e => e.into(),
            })?;
        self.set_membership_period(person_id, org_unit_id, since.as_deref(), Some(until))
    }

    /// Someone moved from one unit to another on `date`: the old membership
    /// becomes history and the new one starts that day.
    pub fn move_membership(
        &self,
        person_id: i64,
        from_unit: i64,
        to_unit: i64,
        date: &str,
        role: Option<String>,
    ) -> Result<()> {
        if from_unit == to_unit {
            return Err(Error::Invalid("pick a different team to move to".into()));
        }
        // Validate everything first so a bad input changes nothing.
        self.get_org_unit(to_unit)?;
        opt_month("date", Some(date))?;
        self.end_membership(person_id, from_unit, date)?;
        self.add_membership(person_id, to_unit, role)?;
        self.set_membership_period(person_id, to_unit, Some(date), None)
    }

    /// Deletes a membership entirely (as if it never existed). To record
    /// that someone left, use [`Vault::end_membership`].
    pub fn remove_membership(&self, person_id: i64, org_unit_id: i64) -> Result<()> {
        let tx = self.tx()?;
        tx.execute(
            "DELETE FROM memberships WHERE person_id = ?1 AND org_unit_id = ?2",
            [person_id, org_unit_id],
        )?;
        fts::reindex_person(&tx, person_id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn person_memberships(&self, person_id: i64) -> Result<Vec<Membership>> {
        let mut stmt = self.conn().prepare(&format!(
            "SELECT {ORG_COLS}, m.role, m.since, m.until, m.kind
               FROM memberships m JOIN org_units o ON o.id = m.org_unit_id
              WHERE m.person_id = ?1
              ORDER BY m.until IS NOT NULL, m.until DESC, m.kind != 'employee', o.name COLLATE NOCASE"
        ))?;
        let n = ORG_COL_COUNT;
        let rows = stmt.query_map([person_id], |r| {
            Ok(Membership {
                org_unit: org_from_row(r, 0)?,
                role: r.get(n)?,
                since: r.get(n + 1)?,
                until: r.get(n + 2)?,
                kind: r.get(n + 3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Direct members of one unit (not of its sub-units): current members
    /// first, then past ones (most recent first).
    pub fn org_unit_members(&self, org_unit_id: i64) -> Result<Vec<Member>> {
        let mut stmt = self.conn().prepare(
            "SELECT p.id, p.name, m.role, m.since, m.until, m.kind FROM memberships m JOIN people p ON p.id = m.person_id
              WHERE m.org_unit_id = ?1
              ORDER BY m.until IS NOT NULL, m.until DESC, p.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([org_unit_id], |r| {
            Ok(Member {
                person: PersonRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                },
                role: r.get(2)?,
                since: r.get(3)?,
                until: r.get(4)?,
                kind: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
