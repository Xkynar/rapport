//! The "landscape": everything in the vault as one graph, for the UI's
//! interactive map of who is where, works on what, knows what and knows whom.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{MembershipKind, Result, Vault};

/// A node. `id` is unique across kinds: `p12` (person), `o3` (org unit),
/// `j5` (project), `g12-3` (a person's "ghost" in a
/// unit they work in but don't belong to, e.g. as an external).
///
/// Org units are boxes: a node's `parent` is the unit box it sits in. A
/// person sits in their home unit (where they're employed) and appears as
/// a ghost in every other unit they currently work in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LandscapeNode {
    pub id: String,
    /// `person`, `company`, `department`, `team` or `project`.
    /// (Skills and topics stay off the map: they're on profiles and in Who to ask.)
    pub kind: String,
    /// The row id in its own table.
    pub ref_id: i64,
    pub label: String,
    /// Secondary line: a person's title, a project's description…
    pub subtitle: Option<String>,
    pub is_me: bool,
    pub has_photo: bool,
    /// Number of edges touching this node.
    pub degree: usize,
    /// The org unit box this node sits in (`o3`), if any.
    #[serde(default)]
    pub parent: Option<String>,
    /// A stand-in for a person in a unit that isn't their home.
    #[serde(default)]
    pub ghost: bool,
    /// Org units: short name; ghosts: how they belong (`external`…);
    /// projects: `ongoing` when it has no planned end.
    #[serde(default)]
    pub tag: Option<String>,
    /// Org units: custom colour (`#rrggbb`).
    #[serde(default)]
    pub color: Option<String>,
}

/// An edge between two node ids.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LandscapeEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    /// `member` (person → org unit, only for past memberships: current ones
    /// are shown by the person sitting inside the unit's box), `ghost`
    /// (ghost → the person it stands for), `project` (person → project),
    /// `works_on` (unit → project it works on),
    /// `relationship` (between two people; one per pair) or `colleague`
    /// (former teammates with no relationship recorded; `label` = the unit).
    pub kind: String,
    /// Role, relationship kind, or skill note.
    pub label: Option<String>,
    /// Sentiment for relationships, level for skills, 0 otherwise.
    pub value: i64,
    /// A past team or project membership (the person has moved on).
    #[serde(default)]
    pub past: bool,
    /// When a past membership ended.
    #[serde(default)]
    pub until: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Landscape {
    pub nodes: Vec<LandscapeNode>,
    pub edges: Vec<LandscapeEdge>,
}

pub fn person_node_id(id: i64) -> String {
    format!("p{id}")
}

fn non_empty(s: String) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

impl Vault {
    /// Builds the whole graph. Nodes are ordered by kind then name; edges by
    /// kind then id, so the output is deterministic.
    pub fn landscape(&self) -> Result<Landscape> {
        let mut nodes = Vec::new();
        for p in self.list_people()? {
            nodes.push(LandscapeNode {
                id: person_node_id(p.id),
                kind: "person".into(),
                ref_id: p.id,
                label: p.name,
                subtitle: p.title,
                is_me: p.is_me,
                has_photo: p.has_photo,
                degree: 0,
                parent: None,
                ghost: false,
                tag: None,
                color: None,
            });
        }
        let units = self.list_org_units()?;
        for u in &units {
            nodes.push(LandscapeNode {
                id: format!("o{}", u.id),
                kind: u.kind.as_str().into(),
                ref_id: u.id,
                label: u.name.clone(),
                subtitle: non_empty(u.description.clone()).or_else(|| non_empty(u.notes.clone())),
                is_me: false,
                has_photo: false,
                degree: 0,
                parent: u.parent_id.map(|p| format!("o{p}")),
                ghost: false,
                tag: non_empty(u.alias.clone()),
                color: non_empty(u.color.clone()),
            });
        }
        for j in self.list_projects()? {
            nodes.push(LandscapeNode {
                id: format!("j{}", j.id),
                kind: "project".into(),
                ref_id: j.id,
                label: j.name,
                subtitle: non_empty(j.description),
                is_me: false,
                has_photo: false,
                degree: 0,
                parent: None,
                ghost: false,
                tag: j.ongoing.then(|| "ongoing".into()),
                color: None,
            });
        }
        let mut edges = Vec::new();
        let conn = self.conn();

        // Current memberships place people in boxes; past ones stay as lines.
        let parent_of: HashMap<i64, Option<i64>> =
            units.iter().map(|u| (u.id, u.parent_id)).collect();
        let depth_of = |mut id: i64| {
            let mut d = 0;
            while let Some(Some(p)) = parent_of.get(&id) {
                id = *p;
                d += 1;
                if d > 50 {
                    break;
                }
            }
            d
        };
        let is_ancestor = |anc: i64, mut id: i64| {
            for _ in 0..50 {
                match parent_of.get(&id) {
                    Some(Some(p)) if *p == anc => return true,
                    Some(Some(p)) => id = *p,
                    _ => return false,
                }
            }
            false
        };

        let mut stmt = conn.prepare(
            "SELECT person_id, org_unit_id, role, until, kind FROM memberships ORDER BY person_id, org_unit_id",
        )?;
        let mut current: HashMap<i64, Vec<(i64, Option<String>, MembershipKind)>> = HashMap::new();
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, MembershipKind>(4)?,
            ))
        })? {
            let (p, o, role, until, kind) = row?;
            if until.is_some() {
                edges.push(LandscapeEdge {
                    id: format!("member-p{p}-o{o}"),
                    source: person_node_id(p),
                    target: format!("o{o}"),
                    kind: "member".into(),
                    label: role,
                    value: 0,
                    past: true,
                    until,
                });
            } else {
                current.entry(p).or_default().push((o, role, kind));
            }
        }

        let mut ghosts = Vec::new();
        for n in nodes.iter_mut().filter(|n| n.kind == "person") {
            let Some(ms) = current.get_mut(&n.ref_id) else {
                continue;
            };
            // Home: an employee membership if any, the most specific unit first.
            ms.sort_by_key(|(o, _, k)| (!k.is_home(), std::cmp::Reverse(depth_of(*o)), *o));
            let home = ms[0].0;
            n.parent = Some(format!("o{home}"));
            for (o, role, kind) in ms.iter().skip(1) {
                // Being in Engineering and in its sub-team is implied by nesting.
                if kind.is_home() && is_ancestor(*o, home) {
                    continue;
                }
                let gid = format!("g{}-{o}", n.ref_id);
                ghosts.push(LandscapeNode {
                    id: gid.clone(),
                    kind: "person".into(),
                    ref_id: n.ref_id,
                    label: n.label.clone(),
                    subtitle: role.clone().or_else(|| n.subtitle.clone()),
                    is_me: n.is_me,
                    has_photo: n.has_photo,
                    degree: 0,
                    parent: Some(format!("o{o}")),
                    ghost: true,
                    tag: Some(kind.as_str().into()),
                    color: None,
                });
                edges.push(LandscapeEdge {
                    id: format!("ghost-{gid}"),
                    source: gid,
                    target: n.id.clone(),
                    kind: "ghost".into(),
                    label: Some(kind.as_str().into()),
                    value: 0,
                    past: false,
                    until: None,
                });
            }
        }
        nodes.extend(ghosts);

        let mut stmt = conn.prepare(
            "SELECT person_id, project_id, role, until FROM project_members ORDER BY person_id, project_id",
        )?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })? {
            let (p, j, role, until) = row?;
            edges.push(LandscapeEdge {
                id: format!("project-p{p}-j{j}"),
                source: person_node_id(p),
                target: format!("j{j}"),
                kind: "project".into(),
                label: role,
                value: 0,
                past: until.is_some(),
                until,
            });
        }

        let mut stmt = conn.prepare(
            "SELECT org_unit_id, project_id FROM project_units ORDER BY org_unit_id, project_id",
        )?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (o, j) = row?;
            edges.push(LandscapeEdge {
                id: format!("works-o{o}-j{j}"),
                source: format!("o{o}"),
                target: format!("j{j}"),
                kind: "works_on".into(),
                label: None,
                value: 0,
                past: false,
                until: None,
            });
        }

        let mut stmt =
            conn.prepare("SELECT id, a_id, b_id, kind, sentiment FROM relationships ORDER BY id")?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })? {
            let (id, from, to, kind, sentiment) = row?;
            edges.push(LandscapeEdge {
                id: format!("rel-{id}"),
                source: person_node_id(from),
                target: person_node_id(to),
                kind: "relationship".into(),
                label: Some(kind),
                value: sentiment,
                past: false,
                until: None,
            });
        }

        // Former colleagues (shared a team in the past) with no relationship
        // of their own: faint lines in the people view. Current teammates
        // need no line, they're grouped together.
        let related: std::collections::HashSet<(String, String)> = edges
            .iter()
            .filter(|e| e.kind == "relationship")
            .flat_map(|e| {
                [
                    (e.source.clone(), e.target.clone()),
                    (e.target.clone(), e.source.clone()),
                ]
            })
            .collect();
        let mut former: Vec<_> = crate::colleagues::colleague_pairs(self)?
            .into_iter()
            .filter(|(_, l)| !l.current)
            .collect();
        former.sort_by_key(|((a, b), _)| (*a, *b));
        for ((a, b), link) in former {
            let (sa, sb) = (person_node_id(a), person_node_id(b));
            if related.contains(&(sa.clone(), sb.clone())) {
                continue;
            }
            edges.push(LandscapeEdge {
                id: format!("colleague-{sa}-{sb}"),
                source: sa,
                target: sb,
                kind: "colleague".into(),
                label: Some(link.unit),
                value: 0,
                past: true,
                until: link.until,
            });
        }

        let mut degree: HashMap<&str, usize> = HashMap::new();
        for e in &edges {
            *degree.entry(&e.source).or_default() += 1;
            *degree.entry(&e.target).or_default() += 1;
        }
        for n in &mut nodes {
            n.degree = degree.get(n.id.as_str()).copied().unwrap_or(0);
        }
        Ok(Landscape { nodes, edges })
    }
}

/// A saved node position on the Landscape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodePosition {
    pub id: String,
    pub x: f64,
    pub y: f64,
}

fn check_mode(mode: &str) -> Result<()> {
    if matches!(mode, "units" | "free") {
        Ok(())
    } else {
        Err(crate::Error::Invalid(format!("unknown layout {mode:?}")))
    }
}

impl Vault {
    /// Where the user placed nodes in a layout mode ("units" or "free").
    pub fn landscape_positions(&self, mode: &str) -> Result<Vec<NodePosition>> {
        check_mode(mode)?;
        let mut st = self.conn().prepare(
            "SELECT node_id, x, y FROM landscape_positions WHERE mode = ?1 ORDER BY node_id",
        )?;
        let rows = st.query_map([mode], |r| {
            Ok(NodePosition {
                id: r.get(0)?,
                x: r.get(1)?,
                y: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Saves positions (adding to or replacing earlier ones).
    pub fn save_landscape_positions(&self, mode: &str, positions: &[NodePosition]) -> Result<()> {
        check_mode(mode)?;
        let tx = self.tx()?;
        for p in positions {
            if !(p.x.is_finite() && p.y.is_finite()) {
                continue;
            }
            tx.execute(
                "INSERT INTO landscape_positions (mode, node_id, x, y) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (mode, node_id) DO UPDATE SET x = excluded.x, y = excluded.y",
                rusqlite::params![mode, p.id, p.x, p.y],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Forgets the saved layout, so the automatic one is used again.
    pub fn reset_landscape_positions(&self, mode: &str) -> Result<()> {
        check_mode(mode)?;
        self.conn()
            .execute("DELETE FROM landscape_positions WHERE mode = ?1", [mode])?;
        Ok(())
    }
}
