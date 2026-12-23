use serde::{Deserialize, Serialize};

use crate::org::{org_from_row, ORG_COLS};
use crate::{OrgUnit, PersonRef, Project, Result, Topic, Vault};

/// Marks the start/end of a matched term inside [`PersonHit::snippet`].
pub const HIGHLIGHT_START: &str = "\u{2}";
pub const HIGHLIGHT_END: &str = "\u{3}";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonHit {
    pub person: PersonRef,
    pub title: Option<String>,
    /// Matched context; matched terms are wrapped in HIGHLIGHT_START/END.
    pub snippet: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchResults {
    pub people: Vec<PersonHit>,
    pub org_units: Vec<OrgUnit>,
    pub projects: Vec<Project>,
    pub topics: Vec<Topic>,
    /// Roles whose name contains the query (ignoring case and accents).
    #[serde(default)]
    pub roles: Vec<crate::RoleCount>,
    /// Interests whose name contains the query.
    #[serde(default)]
    pub interests: Vec<crate::RoleCount>,
}

/// Turns free text into a safe FTS5 query: every word becomes a quoted
/// prefix term, all of which must match. Returns `None` if there are no words.
pub(crate) fn fts_query(input: &str) -> Option<String> {
    let terms: Vec<String> = input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

fn like_pattern(input: &str) -> String {
    let escaped = input
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

impl Vault {
    /// Global search: people via full text (name, title, notes, teams,
    /// projects, skills, log), plus org units, projects and topics by name.
    pub fn search(&self, query: &str, limit: usize) -> Result<SearchResults> {
        let Some(fts) = fts_query(query) else {
            return Ok(SearchResults::default());
        };
        let limit = limit.max(1) as i64;
        let conn = self.conn();

        // Column weights: name, title, notes, orgs, projects, topics, extra.
        let mut stmt = conn.prepare(&format!(
            "SELECT people.id, people.name, {},
                    snippet(people_fts, -1, ?3, ?4, '…', 10)
               FROM people_fts JOIN people ON people.id = people_fts.rowid
              WHERE people_fts MATCH ?1
              ORDER BY bm25(people_fts, 10.0, 5.0, 1.0, 3.0, 3.0, 4.0, 1.0), people.name
              LIMIT ?2",
            crate::people::HEADLINE
        ))?;
        let people = stmt
            .query_map(
                rusqlite::params![fts, limit, HIGHLIGHT_START, HIGHLIGHT_END],
                |r| {
                    Ok(PersonHit {
                        person: PersonRef {
                            id: r.get(0)?,
                            name: r.get(1)?,
                        },
                        title: r.get(2)?,
                        snippet: r.get(3)?,
                    })
                },
            )?
            .collect::<rusqlite::Result<_>>()?;

        let pat = like_pattern(query);
        let mut stmt = conn.prepare(&format!(
            "SELECT {ORG_COLS} FROM org_units o
              WHERE o.name LIKE ?1 ESCAPE '\\' OR o.alias LIKE ?1 ESCAPE '\\'
              ORDER BY o.name COLLATE NOCASE LIMIT ?2"
        ))?;
        let org_units = stmt
            .query_map(rusqlite::params![pat, limit], |r| org_from_row(r, 0))?
            .collect::<rusqlite::Result<_>>()?;

        let mut stmt = conn.prepare(
            "SELECT id, name, ongoing, description FROM projects
              WHERE name LIKE ?1 ESCAPE '\\' OR description LIKE ?1 ESCAPE '\\'
              ORDER BY name COLLATE NOCASE LIMIT ?2",
        )?;
        let projects = stmt
            .query_map(rusqlite::params![pat, limit], |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    ongoing: r.get(2)?,
                    description: r.get(3)?,
                    unit_ids: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut stmt = conn.prepare(
            "SELECT id, name FROM topics WHERE name LIKE ?1 ESCAPE '\\' ORDER BY name COLLATE NOCASE LIMIT ?2",
        )?;
        let topics = stmt
            .query_map(rusqlite::params![pat, limit], |r| {
                Ok(Topic {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let q = crate::exchange::fold_name(query);
        let roles = self
            .list_roles()?
            .into_iter()
            .filter(|r| crate::exchange::fold_name(&r.name).contains(&q))
            .take(limit as usize)
            .collect();
        let interests = self
            .list_interests()?
            .into_iter()
            .filter(|r| crate::exchange::fold_name(&r.name).contains(&q))
            .take(limit as usize)
            .collect();

        Ok(SearchResults {
            people,
            org_units,
            projects,
            topics,
            roles,
            interests,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_query_quotes_every_word_as_prefix() {
        assert_eq!(fts_query("rust  dev"), Some("\"rust\"* \"dev\"*".into()));
        assert_eq!(
            fts_query("\"OR\" NEAR(x) -y"),
            Some("\"OR\"* \"NEAR\"* \"x\"* \"y\"*".into())
        );
        assert_eq!(fts_query("  -- ** "), None);
    }

    #[test]
    fn like_pattern_escapes_wildcards() {
        assert_eq!(like_pattern("50%_a\\"), "%50\\%\\_a\\\\%");
    }
}
