//! Implicit links between people who share (or shared) a team.
//!
//! Nothing is stored: two people are colleagues when they have memberships in
//! the same team or department whose dates overlap. Current colleagues are
//! both still there; former colleagues overlapped in the past. Companies
//! don't count (sharing an employer doesn't mean you know each other).
//!
//! Intro paths treat colleagues as linked unless the pair has a relationship
//! of their own: a relationship the user set always wins, and a negative one
//! blocks the link.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{month_year, PersonRef, Result, Vault};

/// Someone a person works with, or used to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colleague {
    pub person: PersonRef,
    pub unit_id: i64,
    /// The unit's name.
    pub unit: String,
    /// Both are still in the unit.
    pub current: bool,
    /// For former colleagues: when they stopped working together, if known.
    pub until: Option<String>,
}

/// How two people know each other through a unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnitLink {
    pub unit_id: i64,
    pub unit: String,
    pub current: bool,
    pub until: Option<String>,
}

impl UnitLink {
    /// "both in Payments" / "worked together in Platform until Mar 2025".
    pub(crate) fn text(&self) -> String {
        if self.current {
            format!("both in {}", self.unit)
        } else {
            match &self.until {
                Some(u) => format!("worked together in {} until {}", self.unit, month_year(u)),
                None => format!("worked together in {}", self.unit),
            }
        }
    }

    /// Current beats former; among former, the most recent wins.
    fn better_than(&self, other: &UnitLink) -> bool {
        match (self.current, other.current) {
            (true, false) => true,
            (false, true) => false,
            _ => self.until > other.until || (self.until == other.until && self.unit < other.unit),
        }
    }
}

/// Every colleague pair `(lower id, higher id)` with its best link.
pub(crate) fn colleague_pairs(vault: &Vault) -> Result<HashMap<(i64, i64), UnitLink>> {
    // Dates are YYYY-MM or YYYY-MM-DD: compare by month. Unknown start or
    // end means "always" on that side.
    let mut stmt = vault.conn().prepare_cached(
        "SELECT m1.person_id, m2.person_id, o.id, o.name, m1.until, m2.until
           FROM memberships m1
           JOIN memberships m2 ON m2.org_unit_id = m1.org_unit_id AND m1.person_id < m2.person_id
           JOIN org_units o ON o.id = m1.org_unit_id
          WHERE o.kind IN ('team', 'department')
            AND (m1.since IS NULL OR m2.until IS NULL OR substr(m1.since, 1, 7) <= substr(m2.until, 1, 7))
            AND (m2.since IS NULL OR m1.until IS NULL OR substr(m2.since, 1, 7) <= substr(m1.until, 1, 7))",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
        ))
    })?;
    let mut out: HashMap<(i64, i64), UnitLink> = HashMap::new();
    for row in rows {
        let (a, b, unit_id, unit, ua, ub) = row?;
        let until = match (ua, ub) {
            (None, None) => None,
            (Some(x), None) | (None, Some(x)) => Some(x),
            (Some(x), Some(y)) => Some(x.min(y)),
        };
        let link = UnitLink {
            unit_id,
            unit,
            current: until.is_none(),
            until,
        };
        match out.get(&(a, b)) {
            Some(prev) if !link.better_than(prev) => {}
            _ => {
                out.insert((a, b), link);
            }
        }
    }
    Ok(out)
}

impl Vault {
    /// People who share, or shared, a team or department with `person_id`:
    /// current colleagues first, then former ones, most recent first.
    pub fn colleagues(&self, person_id: i64) -> Result<Vec<Colleague>> {
        self.get_person(person_id)?;
        let mut out = Vec::new();
        for ((a, b), link) in colleague_pairs(self)? {
            let other = if a == person_id {
                b
            } else if b == person_id {
                a
            } else {
                continue;
            };
            out.push(Colleague {
                person: self.person_ref(other)?,
                unit_id: link.unit_id,
                unit: link.unit,
                current: link.current,
                until: link.until,
            });
        }
        out.sort_by(|x, y| {
            y.current
                .cmp(&x.current)
                .then_with(|| y.until.cmp(&x.until))
                .then_with(|| {
                    x.person
                        .name
                        .to_lowercase()
                        .cmp(&y.person.name.to_lowercase())
                })
                .then(x.person.id.cmp(&y.person.id))
        });
        Ok(out)
    }
}
