use rusqlite::{params, Row};

use crate::error::invalid;
use crate::{fts, Error, Interaction, InteractionInput, Result, Vault};

fn interaction_from_row(r: &Row<'_>) -> rusqlite::Result<Interaction> {
    Ok(Interaction {
        id: r.get(0)?,
        person_id: r.get(1)?,
        date: r.get(2)?,
        kind: r.get(3)?,
        summary: r.get(4)?,
    })
}

/// Accepts `YYYY-MM-DD` with a plausible month and day.
pub(crate) fn check_date(d: &str) -> Result<()> {
    let b = d.as_bytes();
    let shape_ok = b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if shape_ok {
        let month: u32 = d[5..7].parse().unwrap_or(0);
        let day: u32 = d[8..10].parse().unwrap_or(0);
        if (1..=12).contains(&month) && (1..=31).contains(&day) {
            return Ok(());
        }
    }
    invalid(format!("date must look like YYYY-MM-DD, got {d:?}"))
}

impl Vault {
    pub fn add_interaction(&self, input: &InteractionInput) -> Result<Interaction> {
        check_date(input.date.trim())?;
        self.get_person(input.person_id)?;
        let tx = self.tx()?;
        tx.execute(
            "INSERT INTO interactions (person_id, date, kind, summary) VALUES (?1, ?2, ?3, ?4)",
            params![
                input.person_id,
                input.date.trim(),
                input.kind.trim(),
                input.summary
            ],
        )?;
        let id = tx.last_insert_rowid();
        fts::reindex_person(&tx, input.person_id)?;
        tx.commit()?;
        Ok(Interaction {
            id,
            person_id: input.person_id,
            date: input.date.trim().into(),
            kind: input.kind.trim().into(),
            summary: input.summary.clone(),
        })
    }

    pub fn delete_interaction(&self, id: i64) -> Result<()> {
        let tx = self.tx()?;
        let person: Option<i64> = tx
            .query_row(
                "DELETE FROM interactions WHERE id = ?1 RETURNING person_id",
                [id],
                |r| r.get(0),
            )
            .ok();
        let Some(person) = person else {
            return Err(Error::NotFound(format!("interaction {id}")));
        };
        fts::reindex_person(&tx, person)?;
        tx.commit()?;
        Ok(())
    }

    /// A person's log, newest first.
    pub fn list_interactions(&self, person_id: i64) -> Result<Vec<Interaction>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, person_id, date, kind, summary FROM interactions
              WHERE person_id = ?1 ORDER BY date DESC, id DESC",
        )?;
        let rows = stmt.query_map([person_id], interaction_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
