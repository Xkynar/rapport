use rusqlite::{params, Row};

use crate::error::{invalid, required, scale};
use crate::{Error, PersonRef, Relationship, RelationshipInput, Result, Vault};

const SELECT: &str = "SELECT r.id, a.id, a.name, b.id, b.name, r.kind, r.sentiment, r.notes
                        FROM relationships r
                        JOIN people a ON a.id = r.a_id
                        JOIN people b ON b.id = r.b_id";

fn rel_from_row(r: &Row<'_>) -> rusqlite::Result<Relationship> {
    Ok(Relationship {
        id: r.get(0)?,
        a: PersonRef {
            id: r.get(1)?,
            name: r.get(2)?,
        },
        b: PersonRef {
            id: r.get(3)?,
            name: r.get(4)?,
        },
        kind: r.get(5)?,
        sentiment: r.get(6)?,
        notes: r.get(7)?,
    })
}

impl Vault {
    /// Records how two people get along. There is one relationship per pair
    /// (in either order); saving the pair again replaces kind, sentiment and
    /// notes.
    pub fn upsert_relationship(&self, input: &RelationshipInput) -> Result<Relationship> {
        let kind = required("kind", &input.kind)?;
        scale("sentiment", input.sentiment)?;
        if input.a_id == input.b_id {
            return invalid("a relationship needs two different people");
        }
        self.get_person(input.a_id)?;
        self.get_person(input.b_id)?;
        let (a, b) = (input.a_id.min(input.b_id), input.a_id.max(input.b_id));
        let id: i64 = self.conn().query_row(
            "INSERT INTO relationships (a_id, b_id, kind, sentiment, notes) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (a_id, b_id) DO UPDATE
                SET kind = excluded.kind, sentiment = excluded.sentiment, notes = excluded.notes
             RETURNING id",
            params![a, b, kind, input.sentiment, input.notes],
            |r| r.get(0),
        )?;
        self.get_relationship(id)
    }

    pub fn get_relationship(&self, id: i64) -> Result<Relationship> {
        let mut stmt = self.conn().prepare(&format!("{SELECT} WHERE r.id = ?1"))?;
        let mut rows = stmt.query_map([id], rel_from_row)?;
        match rows.next() {
            Some(r) => Ok(r?),
            None => Err(Error::NotFound(format!("relationship {id}"))),
        }
    }

    /// The relationship between two people, in either order.
    pub fn relationship_between(&self, x: i64, y: i64) -> Result<Option<Relationship>> {
        let mut stmt = self
            .conn()
            .prepare(&format!("{SELECT} WHERE r.a_id = ?1 AND r.b_id = ?2"))?;
        let mut rows = stmt.query_map([x.min(y), x.max(y)], rel_from_row)?;
        Ok(rows.next().transpose()?)
    }

    pub fn delete_relationship(&self, id: i64) -> Result<()> {
        if self
            .conn()
            .execute("DELETE FROM relationships WHERE id = ?1", [id])?
            == 0
        {
            return Err(Error::NotFound(format!("relationship {id}")));
        }
        Ok(())
    }

    /// Everyone `person_id` has a relationship with, by the other person's
    /// name. The person asked about is always `a`.
    pub fn relationships_of(&self, person_id: i64) -> Result<Vec<Relationship>> {
        let mut stmt = self.conn().prepare(&format!(
            "{SELECT} WHERE r.a_id = ?1 OR r.b_id = ?1
              ORDER BY CASE WHEN r.a_id = ?1 THEN b.name ELSE a.name END COLLATE NOCASE"
        ))?;
        let rows = stmt.query_map([person_id], rel_from_row)?;
        rows.map(|r| {
            let mut rel = r?;
            if rel.a.id != person_id {
                std::mem::swap(&mut rel.a, &mut rel.b);
            }
            Ok(rel)
        })
        .collect()
    }

    pub fn list_relationships(&self) -> Result<Vec<Relationship>> {
        let mut stmt = self.conn().prepare(&format!("{SELECT} ORDER BY r.id"))?;
        let rows = stmt.query_map([], rel_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
