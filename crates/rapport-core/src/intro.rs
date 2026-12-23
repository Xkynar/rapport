//! Friendly introduction paths.
//!
//! Two people are linked when they have a relationship whose sentiment is
//! not negative: you wouldn't ask someone to introduce you to a person they
//! don't get along with. People who share or shared a team are linked too
//! (see [`crate::colleagues`]), unless they have a relationship of their own,
//! which always wins. Recorded relationships are tried first.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use crate::colleagues::{colleague_pairs, UnitLink};
use crate::{Error, PersonRef, Result, Vault};

pub(crate) struct FriendlyGraph {
    adj: BTreeMap<i64, BTreeSet<i64>>,
    /// Colleague links, for pairs with no relationship recorded.
    implicit: BTreeMap<i64, BTreeSet<i64>>,
    links: HashMap<(i64, i64), UnitLink>,
}

/// Result of a breadth-first search from one person.
pub(crate) struct Reach {
    start: i64,
    parent: HashMap<i64, i64>,
}

impl Reach {
    /// The path from the start to `to`, inclusive, or `None` if unreachable.
    pub(crate) fn path_to(&self, to: i64) -> Option<Vec<i64>> {
        if to == self.start {
            return Some(vec![to]);
        }
        let mut path = vec![to];
        let mut cur = *self.parent.get(&to)?;
        while cur != self.start {
            path.push(cur);
            cur = self.parent[&cur];
        }
        path.push(self.start);
        path.reverse();
        Some(path)
    }
}

impl FriendlyGraph {
    pub(crate) fn load(vault: &Vault) -> Result<Self> {
        let mut stmt = vault
            .conn()
            .prepare("SELECT a_id, b_id, sentiment FROM relationships")?;
        let mut adj: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        let mut known = HashSet::new();
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })? {
            let (a, b, sentiment) = row?;
            known.insert((a.min(b), a.max(b)));
            if sentiment >= 0 {
                adj.entry(a).or_default().insert(b);
                adj.entry(b).or_default().insert(a);
            }
        }
        let mut implicit: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
        let mut links = colleague_pairs(vault)?;
        links.retain(|pair, _| !known.contains(pair));
        for &(a, b) in links.keys() {
            implicit.entry(a).or_default().insert(b);
            implicit.entry(b).or_default().insert(a);
        }
        Ok(Self {
            adj,
            implicit,
            links,
        })
    }

    /// How `a` and `b` are linked when it's through a unit rather than a
    /// recorded relationship.
    pub(crate) fn unit_link(&self, a: i64, b: i64) -> Option<&UnitLink> {
        self.links.get(&(a.min(b), a.max(b)))
    }

    /// BFS; neighbours are visited in id order so results are deterministic.
    pub(crate) fn bfs(&self, start: i64) -> Reach {
        let mut parent = HashMap::new();
        let mut queue = VecDeque::from([start]);
        let mut seen = BTreeSet::from([start]);
        while let Some(cur) = queue.pop_front() {
            let explicit = self.adj.get(&cur).into_iter().flatten();
            for &next in explicit.chain(self.implicit.get(&cur).into_iter().flatten()) {
                if seen.insert(next) {
                    parent.insert(next, cur);
                    queue.push_back(next);
                }
            }
        }
        Reach { start, parent }
    }
}

impl Vault {
    /// Shortest friendly introduction path from "me" to `to` (both ends
    /// included), or `None` if there is none.
    pub fn intro_path(&self, to: i64) -> Result<Option<Vec<PersonRef>>> {
        let me = self.me_id()?.ok_or(Error::NoMe)?;
        self.intro_path_between(me, to)
    }

    /// Shortest friendly introduction path between any two people.
    pub fn intro_path_between(&self, from: i64, to: i64) -> Result<Option<Vec<PersonRef>>> {
        self.get_person(from)?;
        self.get_person(to)?;
        let reach = FriendlyGraph::load(self)?.bfs(from);
        reach
            .path_to(to)
            .map(|ids| ids.into_iter().map(|id| self.person_ref(id)).collect())
            .transpose()
    }

    /// One line per step of a path: "Ana → Rui: friend (close)" or
    /// "Ana → Rui: both in Payments".
    pub fn describe_path(&self, path: &[PersonRef]) -> Result<Vec<String>> {
        let graph = FriendlyGraph::load(self)?;
        path.windows(2)
            .map(|w| {
                let (a, b) = (&w[0], &w[1]);
                let how = match graph.unit_link(a.id, b.id) {
                    Some(l) => l.text(),
                    None => match self.relationship_between(a.id, b.id)? {
                        Some(r) => format!("{} ({})", r.kind, crate::sentiment_label(r.sentiment)),
                        None => String::new(),
                    },
                };
                Ok(format!("{} → {}: {how}", a.name, b.name))
            })
            .collect()
    }
}
