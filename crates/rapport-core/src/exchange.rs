//! JSON export / import, designed to be read and filled in by people and by
//! LLMs: everything is referenced by name (never by internal id), units are a
//! nested tree, and each person carries their units, projects, skills and log.
//!
//! Import is a merge. Existing things are matched by name (case-insensitive);
//! new ones are added; empty fields are filled in. A value that differs from
//! what's already there is a *conflict*: it is reported and left alone unless
//! the caller asks to overwrite. [`Vault::preview_import`] runs the whole
//! import inside a transaction and rolls it back, so the preview is exactly
//! what [`Vault::apply_import`] would do.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::opt_month;
use crate::interactions::check_date;
use crate::{
    Error, InteractionInput, MembershipKind, OrgKind, OrgUnit, OrgUnitInput, PersonInput,
    ProjectInput, RelationshipInput, Result, Vault,
};

/// Value of the `format` field. Bump on incompatible changes.
pub const EXCHANGE_FORMAT: &str = "rapport/1";
/// Separator between unit names in a unit path: "Acme / Engineering / Payments".
pub const UNIT_PATH_SEP: &str = " / ";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExchangeDoc {
    /// Always `rapport/1`.
    pub format: String,
    pub exported_at: Option<String>,
    /// Name of the person who is "me".
    pub me: Option<String>,
    /// Top-level units (usually companies), each with its sub-units.
    pub units: Vec<UnitX>,
    pub projects: Vec<ProjectX>,
    pub people: Vec<PersonX>,
    pub relationships: Vec<RelationshipX>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitX {
    pub name: String,
    #[serde(default)]
    pub kind: OrgKind,
    #[serde(default)]
    pub short_name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub notes: String,
    /// Sub-units.
    #[serde(default)]
    pub units: Vec<UnitX>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectX {
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// No planned end. Left out = unchanged on import (new projects: not ongoing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ongoing: Option<bool>,
    /// Units (by path, or a unique name) that work on it. Import only adds links.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub teams: Vec<String>,
    /// Older files: "product" means ongoing.
    #[serde(default, skip_serializing)]
    pub kind: Option<String>,
}

impl ProjectX {
    fn ongoing(&self) -> Option<bool> {
        self.ongoing
            .or_else(|| (self.kind.as_deref().map(str::trim) == Some("product")).then_some(true))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonX {
    pub name: String,
    /// Legacy free-text title, only for people in no unit. Roles go on units.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub location: Option<String>,
    pub notes: String,
    pub units: Vec<PersonUnitX>,
    pub projects: Vec<PersonProjectX>,
    pub skills: Vec<SkillX>,
    pub log: Vec<LogX>,
    /// Interests and hobbies ("Cycling").
    pub interests: Vec<String>,
    /// Partner, children… with birth years so ages stay current.
    pub family: Vec<crate::FamilyMember>,
    /// Birthdays, anniversaries and other dates worth remembering.
    pub dates: Vec<crate::KeyDate>,
    /// Legacy: "things to remember" from files saved by older versions. They are
    /// added to the end of the person's notes as "- " lines.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub remember: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonUnitX {
    /// Unit path ("Acme / Engineering / Payments"), or just a name when it is
    /// unique.
    pub unit: String,
    #[serde(default, rename = "type")]
    pub kind: MembershipKind,
    #[serde(default)]
    pub role: Option<String>,
    /// `YYYY-MM` or `YYYY-MM-DD`.
    #[serde(default)]
    pub since: Option<String>,
    /// Set when they left.
    #[serde(default)]
    pub until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonProjectX {
    pub project: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillX {
    pub topic: String,
    /// −2 (very weak) … +2 (expert).
    #[serde(default)]
    pub level: i64,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogX {
    /// `YYYY-MM-DD`
    pub date: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelationshipX {
    /// The two people, by name.
    pub between: [String; 2],
    #[serde(default = "default_rel_kind")]
    pub kind: String,
    /// −2 (hostile) … +2 (close).
    #[serde(default)]
    pub feeling: i64,
    #[serde(default)]
    pub notes: String,
}

fn default_rel_kind() -> String {
    "colleague".into()
}

/// How many things an import adds or changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportCounts {
    pub units: usize,
    pub projects: usize,
    pub people: usize,
    pub memberships: usize,
    pub project_members: usize,
    pub skills: usize,
    pub relationships: usize,
    pub log: usize,
    /// Interests, family members, dates and things to remember.
    pub personal: usize,
}

/// A value in the file that differs from what's in the vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportConflict {
    /// What it is about: "Ana Ribeiro", "Ana Ribeiro in Payments"…
    pub subject: String,
    pub field: String,
    pub current: String,
    pub incoming: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub added: ImportCounts,
    pub updated: ImportCounts,
    /// Differences that were left alone (or, with overwrite, replaced).
    pub conflicts: Vec<ImportConflict>,
    /// Skipped entries and possible duplicates, in plain words.
    pub warnings: Vec<String>,
    /// Whether conflicting values were replaced.
    pub overwrite: bool,
    /// False for a preview.
    pub applied: bool,
}

/// Lowercase, accents removed, spaces collapsed: "  Tomás  SILVA" → "tomas silva".
pub fn fold_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars().flat_map(char::to_lowercase) {
        let base = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'ď' | 'đ' => 'd',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => 'i',
            'ł' => 'l',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ř' => 'r',
            'ś' | 'š' | 'ş' => 's',
            'ť' | 'ţ' => 't',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            'ß' => 's',
            c if c.is_whitespace() => ' ',
            c => c,
        };
        if base == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(base);
    }
    out
}

fn key(s: &str) -> String {
    s.trim().to_lowercase()
}

fn blank(s: &Option<String>) -> bool {
    s.as_deref().map(str::trim).unwrap_or("").is_empty()
}

fn clean(s: &Option<String>) -> Option<String> {
    s.as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(String::from)
}

fn shown(s: &Option<String>) -> String {
    s.clone().unwrap_or_default()
}

impl Vault {
    /// Everything in the vault as an [`ExchangeDoc`].
    pub fn export_doc(&self) -> Result<ExchangeDoc> {
        self.export_some(None)
    }

    /// Only these people, with every relationship that involves one of them.
    /// Units and projects are left out: each person names theirs by path.
    pub fn export_people(&self, ids: &[i64]) -> Result<ExchangeDoc> {
        let only: std::collections::HashSet<i64> = ids.iter().copied().collect();
        self.export_some(Some(&only))
    }

    fn export_some(&self, only: Option<&std::collections::HashSet<i64>>) -> Result<ExchangeDoc> {
        let units = self.list_org_units()?;
        fn tree(units: &[OrgUnit], parent: Option<i64>) -> Vec<UnitX> {
            units
                .iter()
                .filter(|u| u.parent_id == parent)
                .map(|u| UnitX {
                    name: u.name.clone(),
                    kind: u.kind,
                    short_name: u.alias.clone(),
                    description: u.description.clone(),
                    location: u.location.clone(),
                    link: u.link.clone(),
                    color: u.color.clone(),
                    notes: u.notes.clone(),
                    units: tree(units, Some(u.id)),
                })
                .collect()
        }
        let paths = unit_paths(&units);
        let projects = if only.is_some() {
            Vec::new()
        } else {
            self.list_projects()?
        }
        .into_iter()
        .map(|p| ProjectX {
            teams: p
                .unit_ids
                .iter()
                .filter_map(|u| paths.get(u).cloned())
                .collect(),
            name: p.name,
            description: p.description,
            ongoing: Some(p.ongoing),
            kind: None,
        })
        .collect();
        let stored_titles: HashMap<i64, Option<String>> = {
            let mut stmt = self.conn().prepare("SELECT id, title FROM people")?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut people = Vec::new();
        for p in self.list_people()? {
            if only.is_some_and(|o| !o.contains(&p.id)) {
                continue;
            }
            let d = self.person_detail(p.id)?;
            people.push(PersonX {
                name: p.name,
                title: stored_titles.get(&p.id).cloned().flatten(),
                email: p.email,
                phone: p.phone,
                location: p.location,
                notes: p.notes,
                units: d
                    .memberships
                    .into_iter()
                    .map(|m| PersonUnitX {
                        unit: paths[&m.org_unit.id].clone(),
                        kind: m.kind,
                        role: m.role,
                        since: m.since,
                        until: m.until,
                    })
                    .collect(),
                projects: d
                    .projects
                    .into_iter()
                    .map(|r| PersonProjectX {
                        project: r.project.name,
                        role: r.role,
                        since: r.since,
                        until: r.until,
                    })
                    .collect(),
                skills: d
                    .topics
                    .into_iter()
                    .map(|t| SkillX {
                        topic: t.topic.name,
                        level: t.level,
                        note: t.note,
                    })
                    .collect(),
                log: d
                    .interactions
                    .into_iter()
                    .map(|i| LogX {
                        date: i.date,
                        kind: i.kind,
                        summary: i.summary,
                    })
                    .collect(),
                interests: d.personal.interests,
                family: d.personal.family,
                dates: d.personal.dates,
                remember: Vec::new(),
            });
        }
        // Each pair in name order, so exports are stable and easy to diff.
        let mut relationships: Vec<RelationshipX> = self
            .list_relationships()?
            .into_iter()
            .filter(|r| only.is_none_or(|o| o.contains(&r.a.id) || o.contains(&r.b.id)))
            .map(|r| {
                let mut between = [r.a.name, r.b.name];
                between.sort_by_key(|n| fold_name(n));
                RelationshipX {
                    between,
                    kind: r.kind,
                    feeling: r.sentiment,
                    notes: r.notes,
                }
            })
            .collect();
        relationships.sort_by_key(|r| (fold_name(&r.between[0]), fold_name(&r.between[1])));
        let exported_at: String =
            self.conn()
                .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| {
                    r.get(0)
                })?;
        Ok(ExchangeDoc {
            format: EXCHANGE_FORMAT.into(),
            exported_at: Some(exported_at),
            me: self.me()?.map(|p| p.name),
            units: if only.is_some() {
                Vec::new()
            } else {
                tree(&units, None)
            },
            projects,
            people,
            relationships,
        })
    }

    /// The export as pretty-printed JSON.
    pub fn export_json(&self) -> Result<String> {
        serde_json::to_string_pretty(&self.export_doc()?)
            .map_err(|e| Error::Invalid(format!("could not write JSON: {e}")))
    }

    /// What importing `json` would do, without changing anything.
    pub fn preview_import(&self, json: &str, overwrite: bool) -> Result<ImportReport> {
        let doc = parse_doc(json)?;
        let tx = self.tx()?;
        let report = self.import_doc(&doc, overwrite)?;
        drop(tx); // roll back
        Ok(report)
    }

    /// Merges `json` into the vault, all or nothing.
    pub fn apply_import(&self, json: &str, overwrite: bool) -> Result<ImportReport> {
        let doc = parse_doc(json)?;
        let tx = self.tx()?;
        let mut report = self.import_doc(&doc, overwrite)?;
        tx.commit()?;
        report.applied = true;
        Ok(report)
    }

    fn import_doc(&self, doc: &ExchangeDoc, overwrite: bool) -> Result<ImportReport> {
        let mut r = ImportReport {
            overwrite,
            ..Default::default()
        };
        let conflict =
            |r: &mut ImportReport, subject: &str, field: &str, cur: String, inc: String| {
                r.conflicts.push(ImportConflict {
                    subject: subject.into(),
                    field: field.into(),
                    current: cur,
                    incoming: inc,
                });
            };

        // ---- units (a tree, matched by path) ----
        let mut by_path: HashMap<String, i64> = HashMap::new();
        let existing = self.list_org_units()?;
        for (id, path) in unit_paths(&existing) {
            by_path.insert(key(&path), id);
        }
        let mut stack: Vec<(Option<i64>, String, &UnitX)> = doc
            .units
            .iter()
            .rev()
            .map(|u| (None, String::new(), u))
            .collect();
        while let Some((parent, parent_path, u)) = stack.pop() {
            let name = u.name.trim();
            if name.is_empty() {
                r.warnings.push("Skipped a unit with no name".into());
                continue;
            }
            let path = if parent_path.is_empty() {
                name.to_string()
            } else {
                format!("{parent_path}{UNIT_PATH_SEP}{name}")
            };
            let id = match by_path.get(&key(&path)) {
                Some(&id) => {
                    let cur = self.get_org_unit(id)?;
                    let mut next = OrgUnitInput {
                        name: cur.name.clone(),
                        kind: cur.kind,
                        parent_id: cur.parent_id,
                        notes: cur.notes.clone(),
                        alias: cur.alias.clone(),
                        description: cur.description.clone(),
                        location: cur.location.clone(),
                        link: cur.link.clone(),
                        color: cur.color.clone(),
                    };
                    let mut changed = false;
                    if u.kind != cur.kind {
                        conflict(
                            &mut r,
                            &path,
                            "kind",
                            cur.kind.as_str().into(),
                            u.kind.as_str().into(),
                        );
                        if overwrite {
                            next.kind = u.kind;
                            changed = true;
                        }
                    }
                    for (field, inc, slot) in [
                        ("short name", &u.short_name, &mut next.alias),
                        ("description", &u.description, &mut next.description),
                        ("location", &u.location, &mut next.location),
                        ("link", &u.link, &mut next.link),
                        ("colour", &u.color, &mut next.color),
                        ("notes", &u.notes, &mut next.notes),
                    ] {
                        let inc = inc.trim();
                        if inc.is_empty() || inc.eq_ignore_ascii_case(slot.trim()) {
                            continue;
                        }
                        if slot.trim().is_empty() {
                            *slot = inc.to_string();
                            changed = true;
                        } else {
                            conflict(&mut r, &path, field, slot.clone(), inc.to_string());
                            if overwrite {
                                *slot = inc.to_string();
                                changed = true;
                            }
                        }
                    }
                    if changed {
                        self.update_org_unit(id, &next)?;
                        r.updated.units += 1;
                    }
                    id
                }
                None => {
                    if let Some(other) = existing
                        .iter()
                        .find(|e| fold_name(&e.name) == fold_name(name))
                    {
                        r.warnings.push(format!(
                            "Added unit {path}; a unit called {} already exists elsewhere",
                            other.name
                        ));
                    }
                    let created = self.create_org_unit(&OrgUnitInput {
                        name: name.into(),
                        kind: u.kind,
                        parent_id: parent,
                        notes: u.notes.clone(),
                        alias: u.short_name.clone(),
                        description: u.description.clone(),
                        location: u.location.clone(),
                        link: u.link.clone(),
                        color: u.color.clone(),
                    });
                    match created {
                        Ok(c) => {
                            r.added.units += 1;
                            by_path.insert(key(&path), c.id);
                            c.id
                        }
                        Err(Error::Invalid(msg)) => {
                            r.warnings.push(format!("Skipped unit {path}: {msg}"));
                            continue;
                        }
                        Err(e) => return Err(e),
                    }
                }
            };
            for sub in u.units.iter().rev() {
                stack.push((Some(id), path.clone(), sub));
            }
        }
        // A bare name finds a unit when it is unique.
        let resolve_unit =
            |by_path: &HashMap<String, i64>, s: &str| -> std::result::Result<i64, String> {
                let k = key(s)
                    .split('/')
                    .map(str::trim)
                    .collect::<Vec<_>>()
                    .join(UNIT_PATH_SEP);
                if let Some(&id) = by_path.get(&k) {
                    return Ok(id);
                }
                let matches: Vec<i64> = by_path
                    .iter()
                    .filter(|(p, _)| p.rsplit(UNIT_PATH_SEP).next() == Some(k.as_str()))
                    .map(|(_, &id)| id)
                    .collect();
                match matches.as_slice() {
                    [id] => Ok(*id),
                    [] => Err(format!("unknown unit \"{s}\"")),
                    _ => Err(format!(
                        "\"{s}\" matches several units; use the full path, e.g. \"Company / Team\""
                    )),
                }
            };

        // ---- projects ----
        let mut projects: HashMap<String, i64> = self
            .list_projects()?
            .into_iter()
            .map(|p| (key(&p.name), p.id))
            .collect();
        for p in &doc.projects {
            let name = p.name.trim();
            if name.is_empty() {
                r.warnings.push("Skipped a project with no name".into());
                continue;
            }
            match projects.get(&key(name)) {
                Some(&id) => {
                    let cur = self.get_project(id)?;
                    let mut next = ProjectInput {
                        name: cur.name.clone(),
                        description: cur.description.clone(),
                        ongoing: cur.ongoing,
                        unit_ids: None,
                    };
                    let mut changed = false;
                    match p.ongoing() {
                        Some(o) if o != cur.ongoing => {
                            let label =
                                |b: bool| if b { "ongoing" } else { "not ongoing" }.to_string();
                            conflict(&mut r, name, "ongoing", label(cur.ongoing), label(o));
                            if overwrite {
                                next.ongoing = o;
                                changed = true;
                            }
                        }
                        _ => {}
                    }
                    let inc = p.description.trim();
                    if !inc.is_empty() && inc != cur.description.trim() {
                        if cur.description.trim().is_empty() {
                            next.description = inc.into();
                            changed = true;
                        } else {
                            conflict(
                                &mut r,
                                name,
                                "description",
                                cur.description.clone(),
                                inc.into(),
                            );
                            if overwrite {
                                next.description = inc.into();
                                changed = true;
                            }
                        }
                    }
                    if self.import_project_teams(&mut r, id, name, &p.teams, &|t: &str| {
                        resolve_unit(&by_path, t)
                    })? {
                        changed = true;
                    }
                    if changed {
                        self.update_project(id, &next)?;
                        r.updated.projects += 1;
                    }
                }
                None => {
                    let c = self.create_project(&ProjectInput {
                        name: name.into(),
                        description: p.description.clone(),
                        ongoing: p.ongoing().unwrap_or(false),
                        unit_ids: None,
                    })?;
                    self.import_project_teams(&mut r, c.id, name, &p.teams, &|t: &str| {
                        resolve_unit(&by_path, t)
                    })?;
                    projects.insert(key(name), c.id);
                    r.added.projects += 1;
                }
            }
        }

        // ---- people ----
        let mut people: HashMap<String, i64> = HashMap::new();
        let mut folded: HashMap<String, String> = HashMap::new();
        for p in self.list_people()? {
            folded.insert(fold_name(&p.name), p.name.clone());
            people.entry(key(&p.name)).or_insert(p.id);
        }
        for px in &doc.people {
            let name = px.name.trim();
            if name.is_empty() {
                r.warnings.push("Skipped a person with no name".into());
                continue;
            }
            // Old files keep short notes apart, under "remember".
            let px_notes = notes_with(&px.notes, &px.remember).unwrap_or_else(|| px.notes.clone());
            let id = match people.get(&key(name)) {
                Some(&id) => {
                    let cur = self.get_person(id)?;
                    let stored_title: Option<String> = self.conn().query_row(
                        "SELECT title FROM people WHERE id = ?1",
                        [id],
                        |r| r.get(0),
                    )?;
                    let mut next = PersonInput {
                        name: cur.name.clone(),
                        title: None,
                        email: cur.email.clone(),
                        phone: cur.phone.clone(),
                        location: cur.location.clone(),
                        notes: cur.notes.clone(),
                    };
                    let mut changed = false;
                    for (field, inc, slot) in [
                        ("email", &px.email, &mut next.email),
                        ("phone", &px.phone, &mut next.phone),
                        ("location", &px.location, &mut next.location),
                    ] {
                        let Some(inc) = clean(inc) else { continue };
                        if blank(slot) {
                            *slot = Some(inc);
                            changed = true;
                        } else if slot.as_deref().map(str::trim) != Some(inc.as_str()) {
                            conflict(&mut r, name, field, shown(slot), inc.clone());
                            if overwrite {
                                *slot = Some(inc);
                                changed = true;
                            }
                        }
                    }
                    if let Some(inc) = clean(&px.title) {
                        if blank(&stored_title) {
                            next.title = Some(inc);
                            changed = true;
                        } else if stored_title.as_deref().map(str::trim) != Some(inc.as_str()) {
                            conflict(&mut r, name, "title", shown(&stored_title), inc.clone());
                            if overwrite {
                                next.title = Some(inc);
                                changed = true;
                            }
                        }
                    }
                    let inc = px_notes.trim();
                    if !inc.is_empty() && inc != next.notes.trim() {
                        if next.notes.trim().is_empty() {
                            next.notes = inc.into();
                            changed = true;
                        } else {
                            conflict(&mut r, name, "notes", next.notes.clone(), inc.into());
                            if overwrite {
                                next.notes = inc.into();
                                changed = true;
                            }
                        }
                    }
                    if changed {
                        self.update_person(id, &next)?;
                        r.updated.people += 1;
                    }
                    id
                }
                None => {
                    if let Some(other) = folded.get(&fold_name(name)) {
                        r.warnings.push(format!(
                            "Added {name}, who may be the same person as {other}"
                        ));
                    }
                    let c = self.create_person(&PersonInput {
                        name: name.into(),
                        title: px.title.clone(),
                        email: px.email.clone(),
                        phone: px.phone.clone(),
                        location: px.location.clone(),
                        notes: px_notes.clone(),
                    })?;
                    people.insert(key(name), c.id);
                    folded.insert(fold_name(name), name.into());
                    r.added.people += 1;
                    c.id
                }
            };

            // Units
            let current = self.person_memberships(id)?;
            for m in &px.units {
                let unit = match resolve_unit(&by_path, &m.unit) {
                    Ok(u) => u,
                    Err(e) => {
                        r.warnings.push(format!("{name}: skipped {e}"));
                        continue;
                    }
                };
                let (since, until) = match (
                    opt_month("since", m.since.as_deref()),
                    opt_month("until", m.until.as_deref()),
                ) {
                    (Ok(s), Ok(u)) => (s, u),
                    (Err(e), _) | (_, Err(e)) => {
                        r.warnings.push(format!("{name} in {}: {e}", m.unit));
                        (None, None)
                    }
                };
                let subject = format!("{name} in {}", m.unit.trim());
                match current.iter().find(|c| c.org_unit.id == unit) {
                    None => {
                        self.add_membership_as(id, unit, clean(&m.role), Some(m.kind))?;
                        if since.is_some() || until.is_some() {
                            if let Err(Error::Invalid(e)) = self.set_membership_period(
                                id,
                                unit,
                                since.as_deref(),
                                until.as_deref(),
                            ) {
                                r.warnings.push(format!("{subject}: {e}"));
                            }
                        }
                        r.added.memberships += 1;
                    }
                    Some(c) => {
                        let mut changed = false;
                        if c.kind != m.kind {
                            conflict(
                                &mut r,
                                &subject,
                                "type",
                                c.kind.as_str().into(),
                                m.kind.as_str().into(),
                            );
                            if overwrite {
                                self.set_membership_kind(id, unit, m.kind)?;
                                changed = true;
                            }
                        }
                        if let Some(role) = self.canonical_role(&m.role)? {
                            if blank(&c.role) || overwrite {
                                if c.role.as_deref() != Some(role.as_str()) {
                                    if !blank(&c.role) {
                                        conflict(
                                            &mut r,
                                            &subject,
                                            "role",
                                            shown(&c.role),
                                            role.clone(),
                                        );
                                    }
                                    if c.until.is_none() {
                                        crate::history::note_role_change(
                                            self.conn(),
                                            id,
                                            Some(unit),
                                            None,
                                            c.role.as_deref(),
                                            Some(&role),
                                        )?;
                                    }
                                    self.conn().execute(
                                        "UPDATE memberships SET role = ?3 WHERE person_id = ?1 AND org_unit_id = ?2",
                                        rusqlite::params![id, unit, role],
                                    )?;
                                    changed = true;
                                }
                            } else if c.role.as_deref().map(str::trim) != Some(role.as_str()) {
                                conflict(&mut r, &subject, "role", shown(&c.role), role);
                            }
                        }
                        let (mut s2, mut u2) = (c.since.clone(), c.until.clone());
                        for (field, inc, slot) in
                            [("since", &since, &mut s2), ("until", &until, &mut u2)]
                        {
                            let Some(inc) = inc else { continue };
                            if slot.is_none() {
                                *slot = Some(inc.clone());
                                changed = true;
                            } else if slot.as_deref() != Some(inc.as_str()) {
                                conflict(&mut r, &subject, field, shown(slot), inc.clone());
                                if overwrite {
                                    *slot = Some(inc.clone());
                                    changed = true;
                                }
                            }
                        }
                        if (s2.clone(), u2.clone()) != (c.since.clone(), c.until.clone()) {
                            if let Err(Error::Invalid(e)) =
                                self.set_membership_period(id, unit, s2.as_deref(), u2.as_deref())
                            {
                                r.warnings.push(format!("{subject}: {e}"));
                            }
                        }
                        if changed {
                            r.updated.memberships += 1;
                        }
                    }
                }
            }

            // Projects
            let current = self.person_projects(id)?;
            for pp in &px.projects {
                let Some(&pid) = projects.get(&key(&pp.project)) else {
                    // Projects only mentioned on people are created too.
                    let name = pp.project.trim();
                    if name.is_empty() {
                        continue;
                    }
                    let c = self.create_project(&ProjectInput {
                        name: name.into(),
                        ..Default::default()
                    })?;
                    projects.insert(key(name), c.id);
                    r.added.projects += 1;
                    self.add_project_member(c.id, id, clean(&pp.role))?;
                    self.import_project_period(&mut r, id, c.id, name, pp)?;
                    r.added.project_members += 1;
                    continue;
                };
                let subject = format!("{name} on {}", pp.project.trim());
                match current.iter().find(|c| c.project.id == pid) {
                    None => {
                        self.add_project_member(pid, id, clean(&pp.role))?;
                        self.import_project_period(&mut r, id, pid, &subject, pp)?;
                        r.added.project_members += 1;
                    }
                    Some(c) => {
                        if let Some(role) = self.canonical_role(&pp.role)? {
                            if c.role.as_deref().map(str::trim) != Some(role.as_str()) {
                                if blank(&c.role) || overwrite {
                                    if !blank(&c.role) {
                                        conflict(
                                            &mut r,
                                            &subject,
                                            "role",
                                            shown(&c.role),
                                            role.clone(),
                                        );
                                    }
                                    if c.until.is_none() {
                                        crate::history::note_role_change(
                                            self.conn(),
                                            id,
                                            None,
                                            Some(pid),
                                            c.role.as_deref(),
                                            Some(&role),
                                        )?;
                                    }
                                    self.conn().execute(
                                        "UPDATE project_members SET role = ?3 WHERE person_id = ?1 AND project_id = ?2",
                                        rusqlite::params![id, pid, role],
                                    )?;
                                    r.updated.project_members += 1;
                                } else {
                                    conflict(&mut r, &subject, "role", shown(&c.role), role);
                                }
                            }
                        }
                    }
                }
            }

            // Roles set directly above are searchable too.
            crate::fts::reindex_person(self.conn(), id)?;

            // Skills
            let current = self.person_topics(id)?;
            for s in &px.skills {
                if s.topic.trim().is_empty() {
                    continue;
                }
                if !(-2..=2).contains(&s.level) {
                    r.warnings.push(format!(
                        "{name}: skipped {} (level must be −2…2)",
                        s.topic.trim()
                    ));
                    continue;
                }
                let subject = format!("{name}'s {}", s.topic.trim());
                match current.iter().find(|c| key(&c.topic.name) == key(&s.topic)) {
                    None => {
                        let t = self.topic_by_name(&s.topic)?;
                        self.set_person_topic(id, t.id, s.level, &s.note)?;
                        r.added.skills += 1;
                    }
                    Some(c) => {
                        let mut level = c.level;
                        let mut note = c.note.clone();
                        if s.level != c.level {
                            conflict(
                                &mut r,
                                &subject,
                                "level",
                                c.level.to_string(),
                                s.level.to_string(),
                            );
                            if overwrite {
                                level = s.level;
                            }
                        }
                        let inc = s.note.trim();
                        if !inc.is_empty() && inc != c.note.trim() {
                            if c.note.trim().is_empty() {
                                note = inc.into();
                            } else {
                                conflict(&mut r, &subject, "note", c.note.clone(), inc.into());
                                if overwrite {
                                    note = inc.into();
                                }
                            }
                        }
                        if level != c.level || note != c.note {
                            self.set_person_topic(id, c.topic.id, level, &note)?;
                            r.updated.skills += 1;
                        }
                    }
                }
            }

            // Log: add entries that aren't there yet.
            let current = self.list_interactions(id)?;
            for l in &px.log {
                if check_date(&l.date).is_err() {
                    r.warnings.push(format!(
                        "{name}: skipped a log entry with date \"{}\" (use YYYY-MM-DD)",
                        l.date
                    ));
                    continue;
                }
                let dup = current
                    .iter()
                    .any(|c| c.date == l.date.trim() && c.summary.trim() == l.summary.trim());
                if !dup {
                    self.add_interaction(&InteractionInput {
                        person_id: id,
                        date: l.date.trim().into(),
                        kind: l.kind.clone(),
                        summary: l.summary.clone(),
                    })?;
                    r.added.log += 1;
                }
            }

            // Old "things to remember": add the missing ones to the notes.
            if let Some(notes) = notes_with(&self.get_person(id)?.notes, &px.remember) {
                let tx = self.tx()?;
                tx.execute(
                    "UPDATE people SET notes = ?2 WHERE id = ?1",
                    rusqlite::params![id, notes],
                )?;
                crate::fts::reindex_person(&tx, id)?;
                tx.commit()?;
                r.added.personal += 1;
            }

            // Personal: add what's missing, never remove.
            if !(px.interests.is_empty() && px.family.is_empty() && px.dates.is_empty()) {
                let mut cur = self.personal(id)?;
                let before = cur.clone();
                for i in &px.interests {
                    if !i.trim().is_empty()
                        && !cur.interests.iter().any(|c| fold_name(c) == fold_name(i))
                    {
                        cur.interests.push(i.trim().into());
                    }
                }
                for f in &px.family {
                    match cur
                        .family
                        .iter_mut()
                        .find(|c| fold_name(&c.name) == fold_name(&f.name))
                    {
                        None if !f.name.trim().is_empty() => cur.family.push(f.clone()),
                        None => {}
                        Some(c) => {
                            if c.relation.is_empty() {
                                c.relation = f.relation.clone();
                            }
                            if c.birth_year.is_none() {
                                c.birth_year = f.birth_year;
                            }
                            if c.birthday.is_none() {
                                c.birthday = f.birthday.clone();
                            }
                            if c.notes.is_empty() {
                                c.notes = f.notes.clone();
                            }
                        }
                    }
                }
                for kd in &px.dates {
                    if !cur
                        .dates
                        .iter()
                        .any(|c| fold_name(&c.label) == fold_name(&kd.label))
                    {
                        cur.dates.push(kd.clone());
                    }
                }
                if cur != before {
                    let n = (cur.interests.len() + cur.family.len() + cur.dates.len())
                        .saturating_sub(
                            before.interests.len() + before.family.len() + before.dates.len(),
                        );
                    match self.set_personal(id, &cur) {
                        Ok(_) => r.added.personal += n.max(1),
                        Err(Error::Invalid(e)) => r
                            .warnings
                            .push(format!("{name}: skipped personal details: {e}")),
                        Err(e) => return Err(e),
                    }
                }
            }
        }

        // ---- relationships ----
        for rel in &doc.relationships {
            let [a, b] = &rel.between;
            let (Some(&ia), Some(&ib)) = (people.get(&key(a)), people.get(&key(b))) else {
                r.warnings.push(format!(
                    "Skipped the relationship between {} and {}: add both to \"people\"",
                    a.trim(),
                    b.trim()
                ));
                continue;
            };
            if ia == ib || !(-2..=2).contains(&rel.feeling) || rel.kind.trim().is_empty() {
                r.warnings.push(format!(
                    "Skipped the relationship between {} and {}: needs two different people, a kind and a feeling from −2 to 2",
                    a.trim(),
                    b.trim()
                ));
                continue;
            }
            let subject = format!("{} & {}", a.trim(), b.trim());
            match self.relationship_between(ia, ib)? {
                None => {
                    self.upsert_relationship(&RelationshipInput {
                        a_id: ia,
                        b_id: ib,
                        kind: rel.kind.trim().into(),
                        sentiment: rel.feeling,
                        notes: rel.notes.trim().into(),
                    })?;
                    r.added.relationships += 1;
                }
                Some(c) => {
                    let mut next = RelationshipInput {
                        a_id: ia,
                        b_id: ib,
                        kind: c.kind.clone(),
                        sentiment: c.sentiment,
                        notes: c.notes.clone(),
                    };
                    if rel.feeling != c.sentiment {
                        conflict(
                            &mut r,
                            &subject,
                            "feeling",
                            c.sentiment.to_string(),
                            rel.feeling.to_string(),
                        );
                        if overwrite {
                            next.sentiment = rel.feeling;
                        }
                    }
                    if !rel.kind.trim().eq_ignore_ascii_case(c.kind.trim()) {
                        conflict(
                            &mut r,
                            &subject,
                            "kind",
                            c.kind.clone(),
                            rel.kind.trim().into(),
                        );
                        if overwrite {
                            next.kind = rel.kind.trim().into();
                        }
                    }
                    let inc = rel.notes.trim();
                    if !inc.is_empty() && inc != c.notes.trim() {
                        if c.notes.trim().is_empty() {
                            next.notes = inc.into();
                        } else {
                            conflict(&mut r, &subject, "notes", c.notes.clone(), inc.into());
                            if overwrite {
                                next.notes = inc.into();
                            }
                        }
                    }
                    if (next.sentiment, &next.kind, &next.notes) != (c.sentiment, &c.kind, &c.notes)
                    {
                        self.upsert_relationship(&next)?;
                        r.updated.relationships += 1;
                    }
                }
            }
        }

        // ---- me ----
        if let Some(me) = doc.me.as_deref().filter(|m| !m.trim().is_empty()) {
            match (self.me()?, people.get(&key(me))) {
                (None, Some(&id)) => self.set_me(id)?,
                (Some(cur), Some(&id)) if cur.id != id => {
                    conflict(&mut r, "Me", "person", cur.name, me.trim().into());
                    if overwrite {
                        self.set_me(id)?;
                    }
                }
                (_, None) => r
                    .warnings
                    .push(format!("\"me\" is {me}, who isn't in \"people\"")),
                _ => {}
            }
        }
        Ok(r)
    }

    /// Links the named units to a project. Returns whether any link was new.
    fn import_project_teams(
        &self,
        r: &mut ImportReport,
        project: i64,
        name: &str,
        teams: &[String],
        resolve: &dyn Fn(&str) -> std::result::Result<i64, String>,
    ) -> Result<bool> {
        let have = self.get_project(project)?.unit_ids;
        let mut added = false;
        for t in teams.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
            match resolve(t) {
                Ok(u) if !have.contains(&u) => {
                    self.add_project_unit(project, u)?;
                    added = true;
                }
                Ok(_) => {}
                Err(e) => r.warnings.push(format!("Project {name}: {e}")),
            }
        }
        Ok(added)
    }

    fn import_project_period(
        &self,
        r: &mut ImportReport,
        person: i64,
        project: i64,
        subject: &str,
        pp: &PersonProjectX,
    ) -> Result<()> {
        if blank(&pp.since) && blank(&pp.until) {
            return Ok(());
        }
        match self.set_project_member_period(
            project,
            person,
            pp.since.as_deref(),
            pp.until.as_deref(),
        ) {
            Ok(()) => Ok(()),
            Err(Error::Invalid(e)) => {
                r.warnings.push(format!("{subject}: {e}"));
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}

fn parse_doc(json: &str) -> Result<ExchangeDoc> {
    // AI replies often wrap the JSON in a note or a ``` fence: use the object inside.
    let json = match (json.find('{'), json.rfind('}')) {
        (Some(a), Some(b)) if a < b && serde_json::from_str::<ExchangeDoc>(json).is_err() => {
            &json[a..=b]
        }
        _ => json,
    };
    let doc: ExchangeDoc = serde_json::from_str(json).map_err(|e| {
        Error::Invalid(format!(
            "this isn't a Rapport JSON file: {e} (line {}, column {})",
            e.line(),
            e.column()
        ))
    })?;
    if !doc.format.is_empty() && doc.format != EXCHANGE_FORMAT {
        return Err(Error::Invalid(format!(
            "unsupported format \"{}\" (expected \"{EXCHANGE_FORMAT}\")",
            doc.format
        )));
    }
    Ok(doc)
}

/// "Acme / Engineering / Payments" for every unit.
pub(crate) fn unit_paths(units: &[OrgUnit]) -> HashMap<i64, String> {
    let by_id: HashMap<i64, &OrgUnit> = units.iter().map(|u| (u.id, u)).collect();
    units
        .iter()
        .map(|u| {
            let mut names = vec![u.name.as_str()];
            let mut cur = u.parent_id;
            for _ in 0..50 {
                let Some(p) = cur.and_then(|c| by_id.get(&c)) else {
                    break;
                };
                names.push(p.name.as_str());
                cur = p.parent_id;
            }
            names.reverse();
            (u.id, names.join(UNIT_PATH_SEP))
        })
        .collect()
}

/// `notes` with each of `lines` not already in them added at the end as a
/// "- " line, the same way the v8 migration moved "things to remember" into
/// notes. `None` when there's nothing to add.
fn notes_with(notes: &str, lines: &[String]) -> Option<String> {
    let have = fold_name(notes);
    let mut seen = std::collections::HashSet::new();
    let add: Vec<String> = lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !have.contains(&fold_name(l)) && seen.insert(fold_name(l)))
        .map(|l| format!("- {l}"))
        .collect();
    if add.is_empty() {
        return None;
    }
    let base = if notes.trim().is_empty() {
        ""
    } else {
        notes.trim_end()
    };
    let sep = if base.is_empty() { "" } else { "\n\n" };
    Some(format!("{base}{sep}{}", add.join("\n")))
}
