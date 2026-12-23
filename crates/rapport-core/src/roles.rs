//! Roles ("Developer", "Scrum master", "Head of Data"…) as one shared list.
//!
//! A role is the text on a unit membership or project role, but it is kept
//! consistent: when a role is saved, Rapport reuses an existing spelling that
//! matches ignoring case, accents and extra spaces, so "developer" becomes
//! "Developer" if that's already in use. The list of roles is whatever is in
//! use, so there is nothing to clean up when a role stops being used.
//! Renaming a role changes it everywhere; renaming it to an existing role
//! merges the two.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::opt;
use crate::exchange::fold_name;
use crate::{fts, Error, OrgUnit, PersonRef, Result, Vault};

/// A role and how many people have it right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoleCount {
    pub name: String,
    /// People with this role in a current unit membership or project.
    pub people: i64,
}

/// Someone who has a role in a unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoleHolder {
    pub person: PersonRef,
    pub role: String,
    pub unit: OrgUnit,
}

/// Every stored spelling of every role: (spelling, people using it now, all uses).
fn spellings(conn: &rusqlite::Connection) -> Result<Vec<(String, i64, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT role, count(DISTINCT CASE WHEN until IS NULL THEN person_id END), count(*) FROM (
            SELECT role, person_id, until FROM memberships WHERE role IS NOT NULL AND trim(role) <> ''
            UNION ALL
            SELECT role, person_id, until FROM project_members WHERE role IS NOT NULL AND trim(role) <> ''
         ) GROUP BY role",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The most used spelling of each role, keyed by its folded form.
fn canonical_names(conn: &rusqlite::Connection) -> Result<HashMap<String, String>> {
    let mut best: HashMap<String, (String, i64)> = HashMap::new();
    for (name, _, uses) in spellings(conn)? {
        let e = best.entry(fold_name(&name)).or_insert((name.clone(), 0));
        if uses > e.1 || (uses == e.1 && name < e.0) {
            *e = (name, uses);
        }
    }
    Ok(best.into_iter().map(|(k, (n, _))| (k, n)).collect())
}

impl Vault {
    /// The spelling to store for `role`: an existing role that matches it
    /// ignoring case and accents, or the trimmed text. Blank becomes `None`.
    pub(crate) fn canonical_role(&self, role: &Option<String>) -> Result<Option<String>> {
        let Some(role) = opt(role) else {
            return Ok(None);
        };
        let role = role.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok(Some(
            canonical_names(self.conn())?
                .remove(&fold_name(&role))
                .unwrap_or(role),
        ))
    }

    /// All roles in use, by name, with how many people have each one now.
    pub fn list_roles(&self) -> Result<Vec<RoleCount>> {
        let names = canonical_names(self.conn())?;
        let mut counts: HashMap<String, i64> = HashMap::new();
        // Count distinct people per folded role.
        let mut stmt = self.conn().prepare(
            "SELECT DISTINCT role, person_id FROM (
                SELECT role, person_id FROM memberships WHERE until IS NULL AND role IS NOT NULL
                UNION ALL
                SELECT role, person_id FROM project_members WHERE until IS NULL AND role IS NOT NULL
             )",
        )?;
        let rows: Vec<(String, i64)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut seen = std::collections::HashSet::new();
        for (role, person) in rows {
            let k = fold_name(&role);
            if !k.is_empty() && seen.insert((k.clone(), person)) {
                *counts.entry(k).or_default() += 1;
            }
        }
        let mut out: Vec<RoleCount> = names
            .into_iter()
            .map(|(k, name)| RoleCount {
                people: counts.get(&k).copied().unwrap_or(0),
                name,
            })
            .collect();
        out.sort_by_key(|r| fold_name(&r.name));
        Ok(out)
    }

    /// Renames a role everywhere it's used. Renaming it to another existing
    /// role (ignoring case and accents) merges the two. Returns the new name.
    pub fn rename_role(&self, from: &str, to: &str) -> Result<String> {
        let from_key = fold_name(from);
        let to = to.split_whitespace().collect::<Vec<_>>().join(" ");
        if to.is_empty() {
            return Err(Error::Invalid("a role needs a name".into()));
        }
        let old: Vec<String> = spellings(self.conn())?
            .into_iter()
            .map(|(s, _, _)| s)
            .filter(|s| fold_name(s) == from_key)
            .collect();
        if old.is_empty() {
            return Err(Error::NotFound(format!("role \"{}\"", from.trim())));
        }
        // Merging into another role keeps that role's spelling.
        let to_key = fold_name(&to);
        let target = if to_key == from_key {
            to
        } else {
            canonical_names(self.conn())?.remove(&to_key).unwrap_or(to)
        };
        let tx = self.tx()?;
        let mut people = Vec::new();
        for s in &old {
            for table in ["memberships", "project_members"] {
                people.extend(fts::ids_by_text(
                    &tx,
                    &format!("SELECT person_id FROM {table} WHERE role = ?1"),
                    s,
                )?);
                tx.execute(
                    &format!("UPDATE {table} SET role = ?2 WHERE role = ?1"),
                    [s, &target],
                )?;
            }
            tx.execute(
                "UPDATE role_changes SET role = ?2 WHERE role = ?1",
                [s, &target],
            )?;
            tx.execute(
                "UPDATE role_changes SET previous = ?2 WHERE previous = ?1",
                [s, &target],
            )?;
        }
        people.sort_unstable();
        people.dedup();
        fts::reindex_many(&tx, &people)?;
        tx.commit()?;
        Ok(target)
    }

    /// People who have `role` now (ignoring case and accents) in a unit, or
    /// with `unit`, in that unit or any unit inside it. Sorted by name.
    pub fn people_with_role(&self, role: &str, unit: Option<i64>) -> Result<Vec<RoleHolder>> {
        let key = fold_name(role);
        let units: HashMap<i64, OrgUnit> = self
            .list_org_units()?
            .into_iter()
            .map(|u| (u.id, u))
            .collect();
        let within = |mut id: i64| -> bool {
            let Some(root) = unit else { return true };
            for _ in 0..50 {
                if id == root {
                    return true;
                }
                match units.get(&id).and_then(|u| u.parent_id) {
                    Some(p) => id = p,
                    None => return false,
                }
            }
            false
        };
        let mut stmt = self.conn().prepare(
            "SELECT p.id, p.name, m.role, m.org_unit_id FROM memberships m JOIN people p ON p.id = m.person_id
              WHERE m.until IS NULL AND m.role IS NOT NULL",
        )?;
        let rows: Vec<(i64, String, String, i64)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out: Vec<RoleHolder> = rows
            .into_iter()
            .filter(|(_, _, r, u)| fold_name(r) == key && within(*u))
            .filter_map(|(id, name, role, u)| {
                Some(RoleHolder {
                    person: PersonRef { id, name },
                    role,
                    unit: units.get(&u)?.clone(),
                })
            })
            .collect();
        out.sort_by(|a, b| {
            fold_name(&a.person.name)
                .cmp(&fold_name(&b.person.name))
                .then_with(|| a.unit.name.cmp(&b.unit.name))
        });
        Ok(out)
    }
}
