//! "Who should I ask about X?"
//!
//! Each candidate gets a score from how relevant they are to the target
//! (skill level, project role, team membership) plus a smaller social part
//! (how you and they feel about each other, and how short a friendly intro
//! path is). Every point comes with a human-readable reason.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::intro::FriendlyGraph;
use rusqlite::OptionalExtension;

use crate::{level_label, month_year, sentiment_label, MembershipKind, PersonRef, Result, Vault};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
pub enum Target {
    Topic(i64),
    Project(i64),
    OrgUnit(i64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub person: PersonRef,
    pub score: i64,
    pub reasons: Vec<String>,
    /// Friendly intro path from me to them (both ends included), if any.
    pub intro_path: Option<Vec<PersonRef>>,
}

pub const EXPERT_POINTS_PER_LEVEL: i64 = 10;
pub const PROJECT_MEMBER_POINTS: i64 = 15;
pub const DIRECT_TEAM_POINTS: i64 = 15;
pub const SUB_UNIT_POINTS: i64 = 10;
/// Past members keep the knowledge, a bit less fresh than current ones.
pub const PAST_PROJECT_MEMBER_POINTS: i64 = 11;
pub const PAST_DIRECT_TEAM_POINTS: i64 = 11;
pub const PAST_SUB_UNIT_POINTS: i64 = 7;
/// People in a team that works on the project, but not on it themselves.
pub const PROJECT_TEAM_POINTS: i64 = 8;
pub const PAST_PROJECT_TEAM_POINTS: i64 = 6;
/// Per step of your relationship's sentiment (−2…+2).
pub const RELATIONSHIP_POINTS: i64 = 5;

fn until_text(until: &Option<String>) -> String {
    until
        .as_deref()
        .map(|u| format!(" until {}", month_year(u)))
        .unwrap_or_default()
}

struct Acc {
    score: i64,
    reasons: Vec<String>,
}

fn with_role(base: String, role: Option<String>) -> String {
    match role {
        Some(r) if !r.is_empty() => format!("{base} ({r})"),
        _ => base,
    }
}

impl Vault {
    pub fn who_to_ask(&self, target: Target, limit: usize) -> Result<Vec<Candidate>> {
        let mut acc: HashMap<i64, Acc> = HashMap::new();
        let mut add = |id: i64, points: i64, reason: String| {
            let a = acc.entry(id).or_insert(Acc {
                score: 0,
                reasons: Vec::new(),
            });
            a.score += points;
            a.reasons.push(reason);
        };

        match target {
            Target::Topic(topic_id) => {
                let topic = self.get_topic(topic_id)?;
                for h in self.topic_holders(topic_id)? {
                    if h.level <= 0 {
                        continue;
                    }
                    let mut reason =
                        format!("{} at {}", capitalise(level_label(h.level)), topic.name);
                    if !h.note.is_empty() {
                        reason.push_str(&format!(": {}", h.note));
                    }
                    add(h.person.id, h.level * EXPERT_POINTS_PER_LEVEL, reason);
                }
            }
            Target::Project(project_id) => {
                let project = self.get_project(project_id)?;
                let what = format!("project {}", project.name);
                let mut on_project = std::collections::HashSet::new();
                for m in self.project_members(project_id)? {
                    on_project.insert(m.person.id);
                    if m.until.is_none() {
                        add(
                            m.person.id,
                            PROJECT_MEMBER_POINTS,
                            with_role(format!("Works on {what}"), m.role),
                        );
                    } else {
                        let reason =
                            with_role(format!("Worked on {what}{}", until_text(&m.until)), m.role);
                        add(m.person.id, PAST_PROJECT_MEMBER_POINTS, reason);
                    }
                }
                // Teams that work on it: the units linked to the project (and
                // their sub-units). With no links, the units of people currently
                // on the project. Their other members (current and past) know it
                // from the inside.
                let sql = if project.unit_ids.is_empty() {
                    "SELECT DISTINCT m2.person_id, o.name, m2.until, m2.kind
                       FROM project_members pm
                       JOIN memberships m1 ON m1.person_id = pm.person_id AND m1.until IS NULL
                       JOIN org_units o ON o.id = m1.org_unit_id
                       JOIN memberships m2 ON m2.org_unit_id = m1.org_unit_id
                      WHERE pm.project_id = ?1 AND pm.until IS NULL
                      ORDER BY m2.person_id, m2.until IS NOT NULL, o.name"
                } else {
                    "WITH RECURSIVE tree(id, depth) AS (
                         SELECT org_unit_id, 0 FROM project_units WHERE project_id = ?1
                         UNION
                         SELECT o.id, tree.depth + 1 FROM org_units o JOIN tree ON o.parent_id = tree.id
                         WHERE tree.depth < 50
                     )
                     SELECT DISTINCT m.person_id, o.name, m.until, m.kind
                       FROM tree JOIN memberships m ON m.org_unit_id = tree.id
                       JOIN org_units o ON o.id = tree.id
                      ORDER BY m.person_id, m.until IS NOT NULL, o.name"
                };
                let mut stmt = self.conn().prepare(sql)?;
                let rows = stmt.query_map([project_id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, MembershipKind>(3)?,
                    ))
                })?;
                let mut seen = std::collections::HashSet::new();
                for row in rows {
                    let (pid, team, until, mkind) = row?;
                    if on_project.contains(&pid) || !seen.insert(pid) {
                        continue;
                    }
                    if until.is_none() {
                        add(
                            pid,
                            PROJECT_TEAM_POINTS,
                            if mkind.is_home() {
                                format!("In {team}, which works on {}", project.name)
                            } else {
                                format!(
                                    "{} in {team}{}, which works on {}",
                                    kind_label(mkind),
                                    from_text(&self.employer_of(pid)?),
                                    project.name
                                )
                            },
                        );
                    } else {
                        let reason = format!(
                            "Was in {team}{}, which works on {}",
                            until_text(&until),
                            project.name
                        );
                        add(pid, PAST_PROJECT_TEAM_POINTS, reason);
                    }
                }
            }
            Target::OrgUnit(unit_id) => {
                let root = self.get_org_unit(unit_id)?;
                // Members of the unit and all its sub-units; keep each person's closest unit.
                let mut stmt = self.conn().prepare(
                    "WITH RECURSIVE tree(id, depth) AS (
                         SELECT ?1, 0
                         UNION
                         SELECT o.id, tree.depth + 1 FROM org_units o JOIN tree ON o.parent_id = tree.id
                         WHERE tree.depth < 50
                     )
                     SELECT m.person_id, o.name, o.kind, m.role, tree.depth, m.until, m.kind
                       FROM tree JOIN memberships m ON m.org_unit_id = tree.id
                       JOIN org_units o ON o.id = tree.id
                      ORDER BY m.person_id, m.until IS NOT NULL, tree.depth, o.name",
                )?;
                let rows = stmt.query_map([unit_id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, Option<String>>(5)?,
                        r.get::<_, MembershipKind>(6)?,
                    ))
                })?;
                // Rows come current-first, then closest unit first: keep one per person.
                let mut last = None;
                for row in rows {
                    let (pid, name, kind, role, depth, until, mkind) = row?;
                    if last == Some(pid) {
                        continue;
                    }
                    last = Some(pid);
                    if until.is_some() {
                        let (points, reason) = if depth == 0 {
                            (
                                PAST_DIRECT_TEAM_POINTS,
                                format!("Was in {kind} {name}{}", until_text(&until)),
                            )
                        } else {
                            (
                                PAST_SUB_UNIT_POINTS,
                                format!(
                                    "Was in {kind} {name}{}, part of {}",
                                    until_text(&until),
                                    root.name
                                ),
                            )
                        };
                        add(pid, points, with_role(reason, role));
                    } else {
                        // Externals and contractors count like employees: they
                        // do the work. The reason says where they come from.
                        let (head, from) = if mkind.is_home() {
                            (
                                if depth == 0 {
                                    "Member of".to_string()
                                } else {
                                    "In".to_string()
                                },
                                String::new(),
                            )
                        } else {
                            (
                                format!("{} in", kind_label(mkind)),
                                from_text(&self.employer_of(pid)?),
                            )
                        };
                        if depth == 0 {
                            add(
                                pid,
                                DIRECT_TEAM_POINTS,
                                with_role(format!("{head} {kind} {name}{from}"), role),
                            );
                        } else {
                            let reason = with_role(
                                format!("{head} {kind} {name}{from}, part of {}", root.name),
                                role,
                            );
                            add(pid, SUB_UNIT_POINTS, reason);
                        }
                    }
                }
            }
        }

        let me = self.me_id()?;
        if let Some(me) = me {
            acc.remove(&me);
        }

        // Social part.
        let graph = me.map(|_| FriendlyGraph::load(self)).transpose()?;
        let reach = me.zip(graph.as_ref()).map(|(m, g)| g.bfs(m));
        let mut out = Vec::with_capacity(acc.len());
        for (pid, mut a) in acc {
            let mut intro_path = None;
            if let (Some(me), Some(reach)) = (me, reach.as_ref()) {
                if let Some(r) = self.relationship_between(me, pid)? {
                    a.score += r.sentiment * RELATIONSHIP_POINTS;
                    if r.sentiment != 0 {
                        a.reasons
                            .push(format!("You get along: {}", sentiment_label(r.sentiment)));
                    }
                }
                match reach.path_to(pid) {
                    Some(path) => {
                        let hops = path.len() as i64 - 1;
                        a.score += (4 - hops).max(0) * 2;
                        let refs = path
                            .iter()
                            .map(|&id| self.person_ref(id))
                            .collect::<Result<Vec<_>>>()?;
                        let g = graph.as_ref().expect("graph loaded with me");
                        if hops == 1 {
                            a.reasons.push(match g.unit_link(me, pid) {
                                Some(l) if l.current => format!("Your colleague in {}", l.unit),
                                Some(l) => format!("You {}", l.text()),
                                None => "You know them directly".into(),
                            });
                        } else {
                            let via: Vec<&str> = refs[1..refs.len() - 1]
                                .iter()
                                .map(|p| p.name.as_str())
                                .collect();
                            a.reasons.push(format!("Intro via {}", via.join(" → ")));
                            // Say how the steps that go through a team are linked.
                            for w in path.windows(2) {
                                if let Some(l) = g.unit_link(w[0], w[1]) {
                                    let name = |id: i64| {
                                        if id == me {
                                            "you".to_string()
                                        } else {
                                            refs.iter()
                                                .find(|r| r.id == id)
                                                .map(|r| r.name.clone())
                                                .unwrap_or_default()
                                        }
                                    };
                                    let (x, y) = (name(w[0]), name(w[1]));
                                    a.reasons
                                        .push(capitalise(&format!("{x} and {y}: {}", l.text())));
                                }
                            }
                        }
                        intro_path = Some(refs);
                    }
                    None => a.reasons.push("No friendly intro path yet".into()),
                }
            }
            out.push(Candidate {
                person: self.person_ref(pid)?,
                score: a.score,
                reasons: a.reasons,
                intro_path,
            });
        }

        out.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| {
                    a.person
                        .name
                        .to_lowercase()
                        .cmp(&b.person.name.to_lowercase())
                })
                .then(a.person.id.cmp(&b.person.id))
        });
        out.truncate(limit.max(1));
        Ok(out)
    }
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn kind_label(kind: MembershipKind) -> &'static str {
    match kind {
        MembershipKind::Employee => "Employee",
        MembershipKind::External => "External",
        MembershipKind::Contractor => "Contractor",
    }
}

fn from_text(employer: &Option<String>) -> String {
    employer
        .as_ref()
        .map(|e| format!(" (from {e})"))
        .unwrap_or_default()
}

impl Vault {
    /// The top-level unit (usually the company) of someone's current
    /// employee membership, by alias if it has one: "NWC".
    pub fn employer_of(&self, person_id: i64) -> Result<Option<String>> {
        let name = self
            .conn()
            .query_row(
                "WITH RECURSIVE up(id, parent_id, alias, name, depth) AS (
                     SELECT o.id, o.parent_id, o.alias, o.name, 0
                       FROM memberships m JOIN org_units o ON o.id = m.org_unit_id
                      WHERE m.person_id = ?1 AND m.until IS NULL AND m.kind = 'employee'
                     UNION
                     SELECT o.id, o.parent_id, o.alias, o.name, up.depth + 1
                       FROM org_units o JOIN up ON o.id = up.parent_id
                      WHERE up.depth < 50
                 )
                 SELECT CASE WHEN alias != '' THEN alias ELSE name END
                   FROM up WHERE parent_id IS NULL
                  ORDER BY depth DESC, name LIMIT 1",
                [person_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(name)
    }
}
