//! History: how someone moved between units and projects and changed roles.
//!
//! Joining and leaving come from the memberships' `since` / `until`. Role
//! changes are recorded when a current membership's role is saved with a
//! different value.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{Error, MembershipKind, Result, Vault};

/// What happened in one timeline entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimelineKind {
    Joined,
    RoleChanged,
    Left,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineEntry {
    /// `YYYY-MM` or `YYYY-MM-DD`; `None` when it isn't known.
    pub date: Option<String>,
    pub kind: TimelineKind,
    /// The unit or project ("Payments", "Checkout").
    pub place: String,
    /// company / department / team / project / product
    pub place_kind: String,
    pub unit_id: Option<i64>,
    pub project_id: Option<i64>,
    /// The role at that point (the new role for a change).
    pub role: Option<String>,
    /// The role before, for a role change.
    pub previous: Option<String>,
    /// How they belong to the unit (units only).
    pub membership: Option<MembershipKind>,
    /// Set for role changes, which can be deleted.
    pub change_id: Option<i64>,
}

pub(crate) fn today(conn: &Connection) -> Result<String> {
    Ok(conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?)
}

/// Records a role change on a current membership (unit or project) if the
/// role really changed.
pub(crate) fn note_role_change(
    conn: &Connection,
    person: i64,
    unit: Option<i64>,
    project: Option<i64>,
    previous: Option<&str>,
    role: Option<&str>,
) -> Result<()> {
    let norm = |s: Option<&str>| {
        s.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let (previous, role) = (norm(previous), norm(role));
    if previous == role {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO role_changes (person_id, org_unit_id, project_id, date, previous, role)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![person, unit, project, today(conn)?, previous, role],
    )?;
    Ok(())
}

/// The current role on a membership that is still active, or `None` if there
/// is no such membership. The inner option is the role itself.
pub(crate) fn current_role(
    conn: &Connection,
    sql: &str,
    a: i64,
    b: i64,
) -> Result<Option<Option<String>>> {
    Ok(conn
        .query_row(sql, [a, b], |r| r.get::<_, Option<String>>(0))
        .optional()?)
}

impl Vault {
    /// Someone's moves and role changes, newest first. Entries with no known
    /// date come last.
    pub fn person_timeline(&self, person_id: i64) -> Result<Vec<TimelineEntry>> {
        self.get_person(person_id)?;
        let mut out = Vec::new();
        let entry = |date,
                     kind,
                     place: &str,
                     place_kind: &str,
                     unit,
                     project,
                     role: Option<String>,
                     membership| TimelineEntry {
            date,
            kind,
            place: place.to_string(),
            place_kind: place_kind.to_string(),
            unit_id: unit,
            project_id: project,
            role,
            previous: None,
            membership,
            change_id: None,
        };
        for m in self.person_memberships(person_id)? {
            let u = &m.org_unit;
            let kind = u.kind.as_str();
            // The role they joined with is the first recorded "previous", if
            // it changed since; otherwise the current one.
            let first: Option<Option<String>> = self
                .conn()
                .query_row(
                    "SELECT previous FROM role_changes WHERE person_id = ?1 AND org_unit_id = ?2 ORDER BY date, id LIMIT 1",
                    [person_id, u.id],
                    |r| r.get(0),
                )
                .optional()?;
            let joined_role = first.unwrap_or_else(|| m.role.clone());
            out.push(entry(
                m.since.clone(),
                TimelineKind::Joined,
                &u.name,
                kind,
                Some(u.id),
                None,
                joined_role,
                Some(m.kind),
            ));
            if m.until.is_some() {
                out.push(entry(
                    m.until.clone(),
                    TimelineKind::Left,
                    &u.name,
                    kind,
                    Some(u.id),
                    None,
                    m.role.clone(),
                    Some(m.kind),
                ));
            }
        }
        for r in self.person_projects(person_id)? {
            let p = &r.project;
            let kind = "project";
            let first: Option<Option<String>> = self
                .conn()
                .query_row(
                    "SELECT previous FROM role_changes WHERE person_id = ?1 AND project_id = ?2 ORDER BY date, id LIMIT 1",
                    [person_id, p.id],
                    |r| r.get(0),
                )
                .optional()?;
            out.push(entry(
                r.since.clone(),
                TimelineKind::Joined,
                &p.name,
                kind,
                None,
                Some(p.id),
                first.unwrap_or_else(|| r.role.clone()),
                None,
            ));
            if r.until.is_some() {
                out.push(entry(
                    r.until.clone(),
                    TimelineKind::Left,
                    &p.name,
                    kind,
                    None,
                    Some(p.id),
                    r.role.clone(),
                    None,
                ));
            }
        }
        let mut stmt = self.conn().prepare(
            "SELECT c.id, c.date, c.previous, c.role, c.org_unit_id, o.name, o.kind, c.project_id, p.name, p.kind
               FROM role_changes c
               LEFT JOIN org_units o ON o.id = c.org_unit_id
               LEFT JOIN projects p ON p.id = c.project_id
              WHERE c.person_id = ?1",
        )?;
        let rows = stmt.query_map([person_id], |r| {
            let unit: Option<i64> = r.get(4)?;
            Ok(TimelineEntry {
                change_id: Some(r.get(0)?),
                date: Some(r.get(1)?),
                kind: TimelineKind::RoleChanged,
                previous: r.get(2)?,
                role: r.get(3)?,
                unit_id: unit,
                place: if unit.is_some() { r.get(5)? } else { r.get(8)? },
                place_kind: if unit.is_some() { r.get(6)? } else { r.get(9)? },
                project_id: r.get(7)?,
                membership: None,
            })
        })?;
        for e in rows {
            out.push(e?);
        }
        // Newest first; on the same day: joined, then role change, then left,
        // so a move reads "joined B" above "left A".
        let order = |k: TimelineKind| match k {
            TimelineKind::Joined => 0,
            TimelineKind::RoleChanged => 1,
            TimelineKind::Left => 2,
        };
        out.sort_by(|x, y| match (&x.date, &y.date) {
            (Some(a), Some(b)) => b.cmp(a).then(order(x.kind).cmp(&order(y.kind))),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => x
                .place
                .cmp(&y.place)
                .then(order(x.kind).cmp(&order(y.kind))),
        });
        Ok(out)
    }

    /// Removes a recorded role change (for a mistake).
    pub fn delete_role_change(&self, id: i64) -> Result<()> {
        if self
            .conn()
            .execute("DELETE FROM role_changes WHERE id = ?1", [id])?
            == 0
        {
            return Err(Error::NotFound(format!("role change {id}")));
        }
        Ok(())
    }
}
