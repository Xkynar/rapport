use rusqlite::{params, OptionalExtension};

use crate::error::{required, scale};
use crate::{fts, Error, PersonRef, PersonTopic, Result, Topic, TopicHolder, Vault};

const HOLDERS_OF: &str = "SELECT person_id FROM person_topics WHERE topic_id = ?1";

impl Vault {
    /// Returns the topic with this name (case-insensitive), creating it if needed.
    pub fn topic_by_name(&self, name: &str) -> Result<Topic> {
        let name = required("topic name", name)?;
        self.conn().execute(
            "INSERT INTO topics (name) VALUES (?1) ON CONFLICT (name) DO NOTHING",
            [&name],
        )?;
        Ok(self.conn().query_row(
            "SELECT id, name FROM topics WHERE name = ?1",
            [&name],
            |r| {
                Ok(Topic {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            },
        )?)
    }

    pub fn get_topic(&self, id: i64) -> Result<Topic> {
        self.conn()
            .query_row("SELECT id, name FROM topics WHERE id = ?1", [id], |r| {
                Ok(Topic {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("topic {id}")))
    }

    pub fn list_topics(&self) -> Result<Vec<Topic>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT id, name FROM topics ORDER BY name COLLATE NOCASE")?;
        let rows = stmt.query_map([], |r| {
            Ok(Topic {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn rename_topic(&self, id: i64, name: &str) -> Result<Topic> {
        let name = required("topic name", name)?;
        let tx = self.tx()?;
        if tx.execute(
            "UPDATE topics SET name = ?2 WHERE id = ?1",
            params![id, name],
        )? == 0
        {
            return Err(Error::NotFound(format!("topic {id}")));
        }
        fts::reindex_many(&tx, &fts::ids(&tx, HOLDERS_OF, id)?)?;
        tx.commit()?;
        self.get_topic(id)
    }

    pub fn delete_topic(&self, id: i64) -> Result<()> {
        let tx = self.tx()?;
        let holders = fts::ids(&tx, HOLDERS_OF, id)?;
        if tx.execute("DELETE FROM topics WHERE id = ?1", [id])? == 0 {
            return Err(Error::NotFound(format!("topic {id}")));
        }
        fts::reindex_many(&tx, &holders)?;
        tx.commit()?;
        Ok(())
    }

    /// Sets how good a person is at a topic (-2 very weak … 2 expert).
    pub fn set_person_topic(
        &self,
        person_id: i64,
        topic_id: i64,
        level: i64,
        note: &str,
    ) -> Result<()> {
        scale("level", level)?;
        self.get_person(person_id)?;
        self.get_topic(topic_id)?;
        let tx = self.tx()?;
        tx.execute(
            "INSERT INTO person_topics (person_id, topic_id, level, note) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (person_id, topic_id) DO UPDATE SET level = excluded.level, note = excluded.note",
            params![person_id, topic_id, level, note.trim()],
        )?;
        fts::reindex_person(&tx, person_id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn remove_person_topic(&self, person_id: i64, topic_id: i64) -> Result<()> {
        let tx = self.tx()?;
        tx.execute(
            "DELETE FROM person_topics WHERE person_id = ?1 AND topic_id = ?2",
            [person_id, topic_id],
        )?;
        fts::reindex_person(&tx, person_id)?;
        tx.commit()?;
        Ok(())
    }

    /// A person's topics, strongest first.
    pub fn person_topics(&self, person_id: i64) -> Result<Vec<PersonTopic>> {
        let mut stmt = self.conn().prepare(
            "SELECT t.id, t.name, pt.level, pt.note FROM person_topics pt JOIN topics t ON t.id = pt.topic_id
              WHERE pt.person_id = ?1 ORDER BY pt.level DESC, t.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([person_id], |r| {
            Ok(PersonTopic {
                topic: Topic {
                    id: r.get(0)?,
                    name: r.get(1)?,
                },
                level: r.get(2)?,
                note: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Everyone with a rating on this topic, strongest first.
    pub fn topic_holders(&self, topic_id: i64) -> Result<Vec<TopicHolder>> {
        let mut stmt = self.conn().prepare(
            "SELECT p.id, p.name, pt.level, pt.note FROM person_topics pt JOIN people p ON p.id = pt.person_id
              WHERE pt.topic_id = ?1 ORDER BY pt.level DESC, p.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([topic_id], |r| {
            Ok(TopicHolder {
                person: PersonRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                },
                level: r.get(2)?,
                note: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
