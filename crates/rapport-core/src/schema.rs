use rusqlite::Connection;

use crate::{Error, Result};

/// Ordered migrations; `PRAGMA user_version` records how many have run.
const MIGRATIONS: &[&str] = &[
    r#"
CREATE TABLE people (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    title       TEXT,
    email       TEXT,
    phone       TEXT,
    location    TEXT,
    notes       TEXT NOT NULL DEFAULT '',
    is_me       INTEGER NOT NULL DEFAULT 0 CHECK (is_me IN (0, 1)),
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE UNIQUE INDEX people_only_one_me ON people(is_me) WHERE is_me = 1;

CREATE TABLE org_units (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL,
    kind      TEXT NOT NULL CHECK (kind IN ('company', 'department', 'team')),
    parent_id INTEGER REFERENCES org_units(id) ON DELETE SET NULL,
    notes     TEXT NOT NULL DEFAULT ''
);
CREATE INDEX org_units_parent ON org_units(parent_id);

CREATE TABLE memberships (
    person_id   INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    org_unit_id INTEGER NOT NULL REFERENCES org_units(id) ON DELETE CASCADE,
    role        TEXT,
    PRIMARY KEY (person_id, org_unit_id)
);
CREATE INDEX memberships_unit ON memberships(org_unit_id);

CREATE TABLE projects (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('project', 'product')),
    description TEXT NOT NULL DEFAULT ''
);

CREATE TABLE project_members (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    person_id  INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    role       TEXT,
    PRIMARY KEY (project_id, person_id)
);
CREATE INDEX project_members_person ON project_members(person_id);

CREATE TABLE topics (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE person_topics (
    person_id INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    topic_id  INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE,
    level     INTEGER NOT NULL CHECK (level BETWEEN -2 AND 2),
    note      TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (person_id, topic_id)
);
CREATE INDEX person_topics_topic ON person_topics(topic_id);

-- Directed on purpose: (from -> to) is how `from` relates to / feels about `to`.
CREATE TABLE relationships (
    id        INTEGER PRIMARY KEY,
    from_id   INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    to_id     INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL,
    sentiment INTEGER NOT NULL DEFAULT 0 CHECK (sentiment BETWEEN -2 AND 2),
    notes     TEXT NOT NULL DEFAULT '',
    CHECK (from_id <> to_id),
    UNIQUE (from_id, to_id, kind)
);
CREATE INDEX relationships_to ON relationships(to_id);

CREATE TABLE interactions (
    id        INTEGER PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    date      TEXT NOT NULL,
    kind      TEXT NOT NULL DEFAULT '',
    summary   TEXT NOT NULL DEFAULT ''
);
CREATE INDEX interactions_person ON interactions(person_id, date);

-- rowid = people.id; rebuilt per person whenever something about them changes.
CREATE VIRTUAL TABLE people_fts USING fts5(
    name, title, notes, orgs, projects, topics, extra,
    tokenize = 'unicode61 remove_diacritics 2'
);
"#,
    r#"
-- v2: photos live inside the encrypted vault, never as loose files.
CREATE TABLE person_photos (
    person_id  INTEGER PRIMARY KEY REFERENCES people(id) ON DELETE CASCADE,
    photo      BLOB NOT NULL,
    thumb      BLOB NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

-- v2: membership history. A membership with `until` set is a past one: the
-- person moved on but keeps the knowledge and the connections.
-- Dates are `YYYY-MM` or `YYYY-MM-DD`.
ALTER TABLE memberships ADD COLUMN since TEXT;
ALTER TABLE memberships ADD COLUMN until TEXT;
ALTER TABLE project_members ADD COLUMN since TEXT;
ALTER TABLE project_members ADD COLUMN until TEXT;
"#,
    r#"
-- v3: richer org units.
ALTER TABLE org_units ADD COLUMN alias TEXT NOT NULL DEFAULT '';
ALTER TABLE org_units ADD COLUMN description TEXT NOT NULL DEFAULT '';
ALTER TABLE org_units ADD COLUMN location TEXT NOT NULL DEFAULT '';
ALTER TABLE org_units ADD COLUMN link TEXT NOT NULL DEFAULT '';
ALTER TABLE org_units ADD COLUMN color TEXT NOT NULL DEFAULT '';

-- v3: how someone belongs to a unit. `employee` is where they are employed
-- (their home); `external` and `contractor` mean they work in the unit while
-- employed elsewhere (e.g. a consultant embedded in a team at a client).
ALTER TABLE memberships ADD COLUMN kind TEXT NOT NULL DEFAULT 'employee'
    CHECK (kind IN ('employee', 'external', 'contractor'));

-- v3: one relationship per pair of people. Only the vault owner records
-- them, so "A's view of B" and "B's view of A" were the same judgement made
-- twice. Existing rows are merged per pair: the lowest sentiment wins (a
-- tension is the thing to remember), kinds and notes are combined.
CREATE TABLE relationships_v3 (
    id        INTEGER PRIMARY KEY,
    a_id      INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    b_id      INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    kind      TEXT NOT NULL,
    sentiment INTEGER NOT NULL DEFAULT 0 CHECK (sentiment BETWEEN -2 AND 2),
    notes     TEXT NOT NULL DEFAULT '',
    CHECK (a_id < b_id),
    UNIQUE (a_id, b_id)
);
INSERT INTO relationships_v3 (id, a_id, b_id, kind, sentiment, notes)
SELECT MIN(id),
       MIN(from_id, to_id) AS a,
       MAX(from_id, to_id) AS b,
       (SELECT group_concat(k, ', ') FROM (
           SELECT DISTINCT r2.kind AS k FROM relationships r2
            WHERE MIN(r2.from_id, r2.to_id) = MIN(r.from_id, r.to_id)
              AND MAX(r2.from_id, r2.to_id) = MAX(r.from_id, r.to_id)
            ORDER BY r2.id)),
       MIN(sentiment),
       coalesce((SELECT group_concat(n, char(10)) FROM (
           SELECT DISTINCT r2.notes AS n FROM relationships r2
            WHERE MIN(r2.from_id, r2.to_id) = MIN(r.from_id, r.to_id)
              AND MAX(r2.from_id, r2.to_id) = MAX(r.from_id, r.to_id)
              AND trim(r2.notes) != ''
            ORDER BY r2.id)), '')
  FROM relationships r
 GROUP BY MIN(from_id, to_id), MAX(from_id, to_id);
DROP TABLE relationships;
ALTER TABLE relationships_v3 RENAME TO relationships;
CREATE INDEX relationships_b ON relationships(b_id);
"#,
    r#"
-- v4: a role belongs to a unit membership ("Tech lead" in Payments), not to
-- the person. Move each title onto the person's home membership when it has
-- no role yet, and clear it from the person. People in no unit keep theirs.
UPDATE memberships SET role = (SELECT trim(p.title) FROM people p WHERE p.id = memberships.person_id)
 WHERE coalesce(role, '') = '' AND until IS NULL
   AND (person_id, org_unit_id) IN (
       SELECT m.person_id, (SELECT m2.org_unit_id FROM memberships m2 JOIN org_units o ON o.id = m2.org_unit_id
                             WHERE m2.person_id = m.person_id AND m2.until IS NULL
                             ORDER BY m2.kind != 'employee', CASE o.kind WHEN 'team' THEN 0 WHEN 'department' THEN 1 ELSE 2 END, o.id
                             LIMIT 1)
         FROM memberships m JOIN people p ON p.id = m.person_id
        WHERE coalesce(trim(p.title), '') != '')
;
UPDATE people SET title = NULL
 WHERE coalesce(trim(title), '') != ''
   AND EXISTS (SELECT 1 FROM memberships m WHERE m.person_id = people.id AND m.until IS NULL AND m.role = trim(people.title));
"#,
    r#"
-- v5: history of role changes within a unit or project (joins and leaves
-- are already the memberships' since/until).
CREATE TABLE role_changes (
    id          INTEGER PRIMARY KEY,
    person_id   INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    org_unit_id INTEGER REFERENCES org_units(id) ON DELETE CASCADE,
    project_id  INTEGER REFERENCES projects(id) ON DELETE CASCADE,
    date        TEXT NOT NULL,
    previous    TEXT,
    role        TEXT,
    CHECK ((org_unit_id IS NULL) != (project_id IS NULL))
);
CREATE INDEX role_changes_person ON role_changes(person_id);

-- Personal details: family, dates worth remembering, short facts, interests.
CREATE TABLE family_members (
    id         INTEGER PRIMARY KEY,
    person_id  INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    position   INTEGER NOT NULL DEFAULT 0,
    name       TEXT NOT NULL,
    relation   TEXT NOT NULL DEFAULT '',
    birth_year INTEGER,
    birthday   TEXT,               -- MM-DD
    notes      TEXT NOT NULL DEFAULT ''
);
CREATE INDEX family_members_person ON family_members(person_id);
CREATE TABLE key_dates (
    id        INTEGER PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    position  INTEGER NOT NULL DEFAULT 0,
    label     TEXT NOT NULL,
    date      TEXT NOT NULL,       -- YYYY-MM-DD, or MM-DD when the year isn't known
    yearly    INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX key_dates_person ON key_dates(person_id);
CREATE TABLE person_facts (
    id        INTEGER PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    position  INTEGER NOT NULL DEFAULT 0,
    text      TEXT NOT NULL
);
CREATE INDEX person_facts_person ON person_facts(person_id);
CREATE TABLE person_interests (
    person_id INTEGER NOT NULL REFERENCES people(id) ON DELETE CASCADE,
    name      TEXT NOT NULL,
    PRIMARY KEY (person_id, name)
);
CREATE INDEX person_interests_name ON person_interests(name);
"#,
    r#"
-- v6: where you put things on the Landscape. `mode` is "units" (nested
-- boxes) or "free" (units hidden); node ids are the landscape ids (p3, o2…).
CREATE TABLE landscape_positions (
    mode    TEXT NOT NULL,
    node_id TEXT NOT NULL,
    x       REAL NOT NULL,
    y       REAL NOT NULL,
    PRIMARY KEY (mode, node_id)
);
"#,
    r#"
-- v7: one kind of project. "Products" become ongoing projects; the old
-- `kind` column stays (always 'project') so the table needn't be rebuilt.
-- Teams (any unit) can work on several projects, projects have several teams.
ALTER TABLE projects ADD COLUMN ongoing INTEGER NOT NULL DEFAULT 0;
UPDATE projects SET ongoing = 1 WHERE kind = 'product';
UPDATE projects SET kind = 'project';
CREATE TABLE project_units (
    project_id  INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    org_unit_id INTEGER NOT NULL REFERENCES org_units(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, org_unit_id)
);
CREATE INDEX project_units_unit ON project_units(org_unit_id);
"#,
    r#"
-- v8: "Things to remember" were just notes in another place. Each one moves
-- to the end of the person's notes as a "- " line, then the table goes.
UPDATE people SET notes =
    CASE WHEN trim(notes) = '' THEN '' ELSE rtrim(notes, ' ' || char(9, 10, 13)) || char(10, 10) END ||
    (SELECT group_concat('- ' || text, char(10))
       FROM (SELECT text FROM person_facts x WHERE x.person_id = people.id ORDER BY position, id))
 WHERE id IN (SELECT person_id FROM person_facts);
DROP TABLE person_facts;
"#,
];

/// The migration that folded person_facts into notes; search rows are
/// rebuilt after it so they match the new notes.
const FACTS_TO_NOTES: i64 = 8;

pub(crate) const CURRENT_VERSION: i64 = MIGRATIONS.len() as i64;

pub(crate) fn migrate(conn: &Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > CURRENT_VERSION {
        return Err(Error::NewerSchema(version));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    if version < FACTS_TO_NOTES && CURRENT_VERSION >= FACTS_TO_NOTES {
        let ids: Vec<i64> = conn
            .prepare("SELECT id FROM people")?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        crate::fts::reindex_many(conn, &ids)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Things to remember" become "- " lines at the end of the notes.
    #[test]
    fn moves_things_to_remember_into_notes() {
        let conn = Connection::open_in_memory().unwrap();
        for (i, sql) in MIGRATIONS[..7].iter().enumerate() {
            conn.execute_batch(sql).unwrap();
            conn.pragma_update(None, "user_version", (i + 1) as i64)
                .unwrap();
        }
        conn.execute_batch(
            "INSERT INTO people (id, name, notes) VALUES (1, 'Ada', 'Sharp.\n'), (2, 'Bo', '  '), (3, 'Cy', 'Quiet.');
             INSERT INTO person_facts (person_id, position, text) VALUES
                 (1, 1, 'kid starts school'), (1, 0, 'training for a marathon'), (2, 0, 'likes jazz');",
        )
        .unwrap();
        migrate(&conn).unwrap();
        let notes = |id: i64| -> String {
            conn.query_row("SELECT notes FROM people WHERE id = ?1", [id], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(
            notes(1),
            "Sharp.\n\n- training for a marathon\n- kid starts school"
        );
        assert_eq!(notes(2), "- likes jazz");
        assert_eq!(notes(3), "Quiet.");
        let hits: i64 = conn
            .query_row(
                "SELECT count(*) FROM people_fts WHERE people_fts MATCH 'notes:marathon'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(hits, 1);
    }

    /// A vault made by v0.1 (schema 1) keeps its data and gains the v2 columns.
    #[test]
    fn upgrades_a_version_1_vault() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute_batch(
            "INSERT INTO people (id, name, title) VALUES (1, 'Ada', 'Staff engineer'), (2, 'Bo', 'Designer'), (3, 'Cy', NULL), (4, 'Dee', ' Architect ');
             INSERT INTO relationships (from_id, to_id, kind, sentiment, notes) VALUES
                 (1, 2, 'peer', 1, 'great reviewer'),
                 (2, 1, 'peer', -1, 'we clashed in 2024'),
                 (2, 1, 'mentor', 2, ''),
                 (3, 2, 'friend', 2, '');
             INSERT INTO org_units (id, name, kind) VALUES (1, 'Platform', 'team');
             INSERT INTO memberships (person_id, org_unit_id, role) VALUES (1, 1, 'lead'), (4, 1, NULL);
             INSERT INTO projects (id, name, kind) VALUES (1, 'Atlas', 'product');
             INSERT INTO project_members (project_id, person_id) VALUES (1, 1);",
        )
        .unwrap();

        migrate(&conn).unwrap();
        let v: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, CURRENT_VERSION);
        let (role, since, until): (String, Option<String>, Option<String>) = conn
            .query_row(
                "SELECT role, since, until FROM memberships WHERE person_id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(
            (role.as_str(), since, until),
            ("lead", None, None),
            "old memberships stay current, an existing role is kept"
        );
        let titles: Vec<Option<String>> = conn
            .prepare("SELECT title FROM people ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            titles,
            vec![
                Some("Staff engineer".to_string()),
                Some("Designer".to_string()),
                None,
                None
            ],
            "a title only moves onto a membership that has no role; people in no unit keep theirs"
        );
        let dee: Option<String> = conn
            .query_row(
                "SELECT role FROM memberships WHERE person_id = 4",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            dee.as_deref(),
            Some("Architect"),
            "Dee's title moved onto her unit"
        );
        let until: Option<String> = conn
            .query_row("SELECT until FROM project_members", [], |r| r.get(0))
            .unwrap();
        assert_eq!(until, None);
        let (kind, ongoing): (String, bool) = conn
            .query_row("SELECT kind, ongoing FROM projects", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(
            (kind.as_str(), ongoing),
            ("project", true),
            "v7: a product is now an ongoing project"
        );
        let (kind, alias): (String, String) = conn
            .query_row(
                "SELECT m.kind, o.alias FROM memberships m JOIN org_units o ON o.id = m.org_unit_id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(
            (kind.as_str(), alias.as_str()),
            ("employee", ""),
            "v3 defaults"
        );

        // Running again is a no-op.
        migrate(&conn).unwrap();
    }
}
