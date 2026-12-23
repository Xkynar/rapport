//! Tools for AI assistants (served over MCP by the desktop app).
//!
//! The assistant reads and writes the same name-based `rapport/1` format as
//! JSON import/export, so a save is a small import: it merges, never deletes
//! and leaves differing values alone unless asked to replace them. On top of
//! the import, a field sent as `null` is emptied. Everything
//! here is plain data in, plain data out; the transport lives in the app.
//! Deleting and renaming have their own tools (`remove`, `rename`).

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::exchange::{fold_name, unit_paths};
use crate::search::{HIGHLIGHT_END, HIGHLIGHT_START};
use crate::{Candidate, Error, ImportCounts, ImportReport, Result, Target, Vault};

/// Shown to the assistant once, when it connects.
pub const INSTRUCTIONS: &str = "Rapport is the user's private map of the people they work with: \
units (company / department / team) with each person's role, projects (and the teams on them), skills, \
interests, and how people get along. Use it to add or update people the user mentions, and to find \
who to talk to (get_unit lists everyone in a team): whenever a task stalls on something only a person can answer (an unclear \
requirement, a system nobody documented, a decision owner), call who_to_ask and suggest the person \
and the friendliest way to reach them. Everything stays on the user's computer.";

/// Most people listed by `overview`; beyond that, use `find`.
const OVERVIEW_PEOPLE: usize = 400;

/// The tools, as MCP `tools/list` entries, in a fixed order.
pub fn tools() -> Value {
    let schema: Value =
        serde_json::from_str(include_str!("../../../docs/llm/rapport.schema.json")).unwrap();
    // The format's schema, with `$defs` hoisted so its `#/$defs/…` refs still
    // resolve from the tool's input schema, and nothing required.
    let mut changes = schema.clone();
    let obj = changes.as_object_mut().unwrap();
    let mut defs = obj.remove("$defs").unwrap_or(Value::Null);
    allow_nulls(&mut defs);
    for k in ["$schema", "$id", "title", "required"] {
        obj.remove(k);
    }
    obj.insert(
        "description".into(),
        "Only what is new or changed, in the rapport/1 format (people, units, projects, \
         relationships, me). Leave \"format\" out or set it to \"rapport/1\". A field left out \
         stays as it is; a field set to null is cleared (e.g. \"phone\": null)."
            .into(),
    );
    let read_only = json!({ "readOnlyHint": true, "openWorldHint": false });
    json!([
        {
            "name": "overview",
            "title": "Overview",
            "description": "Lists who \"me\" (the user) is with their current units, roles and projects; every unit path, project, role, topic and interest; and everyone's name with their headline role. Call it once before adding people so you reuse exact existing names (people, units and roles are matched by name; a different spelling creates a duplicate).",
            "inputSchema": { "type": "object", "properties": {} },
            "annotations": read_only,
        },
        {
            "name": "find",
            "title": "Find",
            "description": "Full-text search across people (names, roles, notes, units, projects, skills, log), units, projects, topics, roles and interests. Use it to check whether someone already exists before adding them, and to look things up.",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string", "description": "Words to look for, e.g. \"payments\" or \"Ana\"." } },
                "required": ["query"],
            },
            "annotations": read_only,
        },
        {
            "name": "get_unit",
            "title": "Get unit",
            "description": "Everyone in a unit (company, department or team) with their role, in one call and never truncated, plus the unit's details, sub-units and the projects it works on. Use it for \"who is on my team / in Payments?\". Members of sub-units are included unless sub_units is false; people who left are only counted unless former is true.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "unit": { "type": "string", "description": "Unit path (\"Acme / Payments\") or a unique unit name." },
                    "sub_units": { "type": "boolean", "default": true },
                    "former": { "type": "boolean", "default": false, "description": "Also list people who left, with their until date." }
                },
                "required": ["unit"],
            },
            "annotations": read_only,
        },
        {
            "name": "get_people",
            "title": "Get people",
            "description": "Everything known about these people in the rapport/1 format: units with role and dates, projects, skills, interests, family, key dates, log, every relationship they are part of, and former colleagues (people they shared a team with, derived from unit dates, not stored). Read a person before changing them.",
            "inputSchema": {
                "type": "object",
                "properties": { "names": { "type": "array", "items": { "type": "string" }, "minItems": 1 } },
                "required": ["names"],
            },
            "annotations": read_only,
        },
        {
            "name": "save",
            "title": "Save changes",
            "description": "Adds or updates people, units, projects and relationships. Send only what is new or changed; anything left out stays as it is. To empty a field (a phone number, email, role, notes, a unit's link…), send it as null, e.g. {\"people\":[{\"name\":\"Ana\",\"phone\":null}]}; an empty string leaves it alone. Use remove to delete things, rename to fix a name. Before saving a new person: check they don't exist (find), and ask the user, in one short question, for what's missing and useful, such as their unit and role, projects, and how they get along with the user and others. Put roles on unit memberships (person.units[].role), not in notes. Record someone leaving a unit with \"until\" (YYYY-MM). The user is the person named in overview's \"me\": \"I dislike him\" is a relationship between that name and him with a negative feeling (-2 hostile … 2 close). A value that differs from what's stored is reported as a conflict and kept; confirm with the user, then save again with replace_conflicting: true. Mark guesses as such in notes.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "changes": changes,
                    "replace_conflicting": {
                        "type": "boolean",
                        "default": false,
                        "description": "Replace stored values that differ from the ones sent. Only after the user agreed."
                    }
                },
                "required": ["changes"],
                "$defs": defs,
            },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
        },
        {
            "name": "remove",
            "title": "Remove",
            "description": "Deletes things, all or nothing. Deleting can't be undone, so first tell the user exactly what will go and get a clear yes. To record that someone left a unit or project, prefer save with \"until\" (keeps history) over removing the membership. Deleting a person also deletes their memberships, skills, relationships, log and personal details; deleting a unit moves its sub-units to the top level. Each item names what to remove with \"what\" and the fields that kind needs: person (person); unit (unit); project (project); topic (topic); unit_membership (person, unit); project_role (person, project); relationship (person, with); skill (person, topic); log_entry (person, date, optional text to pick among entries that day); interest, family_member, key_date (person, text = the interest, family member's name or date label); field (field = the field to empty, plus whose: person for title/email/phone/location/notes; unit for short_name/description/location/link/color/notes; project for description; person + unit for that membership's role/since/until; person + project for that project role's role/since/until; person + with for the relationship's notes; person + topic for that skill's note). Emptying a field can also be done with save by sending it as null.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "items": {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "properties": {
                                "what": { "enum": ["person", "unit", "project", "topic", "unit_membership", "project_role", "relationship", "skill", "log_entry", "interest", "family_member", "key_date", "field"] },
                                "person": { "type": "string" },
                                "unit": { "type": "string", "description": "Unit path (\"Acme / Payments\") or a unique unit name." },
                                "project": { "type": "string" },
                                "topic": { "type": "string" },
                                "with": { "type": "string", "description": "The other person in a relationship." },
                                "date": { "type": "string", "description": "YYYY-MM-DD" },
                                "text": { "type": "string" },
                                "field": { "type": "string", "description": "For what = field: the field to empty, e.g. phone." }
                            },
                            "required": ["what"]
                        }
                    }
                },
                "required": ["items"],
            },
            "annotations": { "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false },
        },
        {
            "name": "rename",
            "title": "Rename or move",
            "description": "Renames a person, unit, project, role, topic or interest everywhere it's used (renaming a role or interest to an existing one merges them). For a unit, \"parent\" also moves it under another unit (\"\" = top level). Saving a different spelling with save would create a duplicate instead, so use this for corrections.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "what": { "enum": ["person", "unit", "project", "role", "topic", "interest"] },
                    "from": { "type": "string", "description": "Current name (unit path for units)." },
                    "to": { "type": "string", "description": "New name. Leave out to only move a unit." },
                    "parent": { "type": "string", "description": "Units only: path of the new parent unit, or \"\" for top level." }
                },
                "required": ["what", "from"],
            },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false },
        },
        {
            "name": "who_to_ask",
            "title": "Who to ask",
            "description": "Finds the best people to talk to about a topic, project or team, all of them ranked with reasons (skills, project roles, team membership, how well the user gets on with them) and the friendliest introduction path from the user (absent when there is none). Use it proactively when a task hits a question that documentation can't answer, then suggest who to contact and who could introduce the user.",
            "inputSchema": {
                "type": "object",
                "properties": { "about": { "type": "string", "description": "A topic, project or team, or a short question mentioning one." } },
                "required": ["about"],
            },
            "annotations": read_only,
        },
        {
            "name": "intro_path",
            "title": "Introduction path",
            "description": "The shortest chain of friendly relationships from the user (or from another person) to someone, i.e. who could introduce them. People who share or shared a team count as linked unless they have a relationship of their own; \"steps\" says how each pair knows each other.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "to": { "type": "string" },
                    "from": { "type": "string", "description": "Defaults to the user (\"me\")." }
                },
                "required": ["to"],
            },
            "annotations": read_only,
        },
    ])
}

/// What a tool call produced.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    /// JSON for the assistant.
    pub text: String,
    /// For writes: what changed, in plain words ("added 1 person, 2 relationships").
    pub changed: Option<String>,
}

/// Fields an assistant can empty, by whose they are. Person fields are
/// column names of `people`.
const CLEARABLE: &[(&str, &[&str])] = &[
    ("person", &["title", "email", "phone", "location", "notes"]),
    (
        "unit",
        &[
            "short_name",
            "description",
            "location",
            "link",
            "color",
            "notes",
        ],
    ),
    ("project", &["description"]),
    ("unit_membership", &["role", "since", "until"]),
    ("project_role", &["role", "since", "until"]),
    ("relationship", &["notes"]),
    ("skill", &["note"]),
];

/// Whose field a clear names, from the keys it has: person + with is a
/// relationship, person + topic a skill, person + unit a unit membership,
/// person + project a project role; otherwise a person, unit or project.
fn clear_kind(item: &Value) -> Result<&'static str> {
    let has = |k: &str| {
        item.get(k)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    };
    Ok(match (has("person"), has("with"), has("topic"), has("unit"), has("project")) {
        (true, true, ..) => "relationship",
        (true, _, true, ..) => "skill",
        (true, _, _, true, _) => "unit_membership",
        (true, _, _, _, true) => "project_role",
        (true, ..) => "person",
        (false, _, _, true, _) => "unit",
        (false, _, _, _, true) => "project",
        _ => {
            return Err(Error::Invalid(
                "say whose field to clear: person, unit or project (plus unit, project, with or topic for a person's membership, project role, relationship or skill)".into(),
            ))
        }
    })
}

/// "Ana's phone", for messages about a clear.
fn clear_subject(item: &Value) -> String {
    let s = |k: &str| item.get(k).and_then(Value::as_str).unwrap_or_default();
    let whose = [s("person"), s("unit"), s("project")]
        .into_iter()
        .find(|w| !w.is_empty())
        .unwrap_or("its");
    let field = s("field").replace('_', " ");
    if whose == "its" {
        format!("its {field}")
    } else {
        format!("{whose}'s {field}")
    }
}

/// Takes the explicit nulls out of a `save` (so the import, which reads them
/// as "left out", never sees them) and returns them as clears for
/// [`Vault::ai_clear`].
fn take_nulls(changes: &mut Value) -> Vec<Value> {
    let mut clears = Vec::new();
    let mut take = |obj: &mut Value, fields: &[&str], whose: Value| {
        let Some(o) = obj.as_object_mut() else { return };
        for f in fields {
            if o.get(*f).is_some_and(Value::is_null) {
                o.remove(*f);
                let mut c = whose.clone();
                c["field"] = (*f).into();
                clears.push(c);
            }
        }
    };
    let fields = |kind: &str| CLEARABLE.iter().find(|(k, _)| *k == kind).unwrap().1;

    // Units nest; clears name them by path.
    let mut stack: Vec<(String, &mut Value)> = Vec::new();
    if let Some(units) = changes.get_mut("units").and_then(Value::as_array_mut) {
        stack.extend(units.iter_mut().map(|u| (String::new(), u)));
    }
    while let Some((parent, u)) = stack.pop() {
        let Some(name) = u.get("name").and_then(Value::as_str).map(str::to_string) else {
            continue;
        };
        let path = if parent.is_empty() {
            name
        } else {
            format!("{parent} / {name}")
        };
        take(u, fields("unit"), json!({ "unit": path }));
        if let Some(subs) = u.get_mut("units").and_then(Value::as_array_mut) {
            stack.extend(subs.iter_mut().map(|s| (path.clone(), s)));
        }
    }
    for p in changes
        .get_mut("projects")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(name) = p.get("name").and_then(Value::as_str).map(str::to_string) {
            take(p, fields("project"), json!({ "project": name }));
        }
    }
    for p in changes
        .get_mut("people")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        let Some(name) = p.get("name").and_then(Value::as_str).map(str::to_string) else {
            continue;
        };
        take(p, fields("person"), json!({ "person": name }));
        for (list, key, kind) in [
            ("units", "unit", "unit_membership"),
            ("projects", "project", "project_role"),
            ("skills", "topic", "skill"),
        ] {
            for e in p
                .get_mut(list)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                if let Some(of) = e.get(key).and_then(Value::as_str).map(str::to_string) {
                    take(e, fields(kind), json!({ "person": name, key: of }));
                }
            }
        }
    }
    for r in changes
        .get_mut("relationships")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some([a, b]) = r
            .get("between")
            .and_then(Value::as_array)
            .map(|v| {
                v.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
            .as_deref()
        {
            let whose = json!({ "person": a, "with": b });
            take(r, fields("relationship"), whose);
        }
    }
    clears
}

/// The `save` tool's copy of the format's schema, with `null` allowed on every
/// field that can be cleared, saying what it does.
fn allow_nulls(defs: &mut Value) {
    let mark = |field: &mut Value| {
        let Some(f) = field.as_object_mut() else {
            return;
        };
        // A `$ref` is a month, which already allows null.
        if f.contains_key("type") {
            f.insert("type".into(), json!(["string", "null"]));
        }
        let note = "null clears it; left out keeps it.";
        let d = match f.get("description").and_then(Value::as_str) {
            Some(d) => format!("{d} {note}"),
            None => "Null clears it; left out keeps it.".into(),
        };
        f.insert("description".into(), d.into());
    };
    let each = |def: &mut Value, kind: &str| {
        for f in CLEARABLE.iter().find(|(k, _)| *k == kind).unwrap().1 {
            if let Some(field) = def.get_mut("properties").and_then(|p| p.get_mut(*f)) {
                mark(field);
            }
        }
    };
    for (def, kind) in [
        ("unit", "unit"),
        ("project", "project"),
        ("person", "person"),
        ("relationship", "relationship"),
    ] {
        each(&mut defs[def], kind);
    }
    for (list, kind) in [
        ("units", "unit_membership"),
        ("projects", "project_role"),
        ("skills", "skill"),
    ] {
        each(&mut defs["person"]["properties"][list]["items"], kind);
    }
}

fn out(mut v: Value) -> Result<ToolOutput> {
    prune(&mut v);
    Ok(ToolOutput {
        text: v.to_string(),
        changed: None,
    })
}

/// Drops nulls, empty strings, empty lists and empty objects, recursively, so
/// answers carry only what is known. Numbers and booleans always stay.
fn prune(v: &mut Value) -> bool {
    match v {
        Value::Null => false,
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => {
            a.retain_mut(prune);
            !a.is_empty()
        }
        Value::Object(o) => {
            o.retain(|_, x| prune(x));
            !o.is_empty()
        }
        _ => true,
    }
}

/// Most people `find` lists per query, and `who_to_ask` lists as "also mentioned".
const FIND_PEOPLE: usize = 25;
const MENTIONED: usize = 10;

fn arg<'a>(args: &'a Value, name: &str) -> Result<&'a str> {
    args.get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Error::Invalid(format!("\"{name}\" is required")))
}

fn plain(s: &str) -> String {
    s.replace(HIGHLIGHT_START, "").replace(HIGHLIGHT_END, "")
}

/// "1 person, 2 relationships".
pub fn counts_text(c: &ImportCounts) -> String {
    let parts: Vec<String> = [
        (c.people, "person", "people"),
        (c.units, "unit", "units"),
        (c.memberships, "unit membership", "unit memberships"),
        (c.projects, "project", "projects"),
        (c.project_members, "project role", "project roles"),
        (c.skills, "skill", "skills"),
        (c.relationships, "relationship", "relationships"),
        (c.log, "log entry", "log entries"),
        (c.personal, "personal detail", "personal details"),
    ]
    .into_iter()
    .filter(|(n, _, _)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
    .collect();
    parts.join(", ")
}

/// Whole-word containment on folded text: "who knows kubernetes networking"
/// contains "kubernetes".
fn mentions(haystack: &str, needle: &str) -> bool {
    let n = fold_name(needle);
    if n.is_empty() {
        return false;
    }
    let h = format!(
        " {} ",
        fold_name(haystack).replace(|c: char| !c.is_alphanumeric(), " ")
    );
    let n2 = format!(" {} ", n.replace(|c: char| !c.is_alphanumeric(), " "));
    h.contains(&n2) || fold_name(haystack) == n
}

impl Vault {
    /// Runs one assistant tool.
    pub fn assistant_call(&self, tool: &str, args: &Value) -> Result<ToolOutput> {
        match tool {
            "overview" => self.ai_overview(),
            "find" => self.ai_find(arg(args, "query")?),
            "get_people" => {
                let names: Vec<&str> = args
                    .get("names")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default();
                if names.is_empty() {
                    return Err(Error::Invalid("\"names\" needs at least one name".into()));
                }
                self.ai_get_people(&names)
            }
            "save" => {
                let changes = args
                    .get("changes")
                    .filter(|c| c.is_object())
                    .ok_or_else(|| Error::Invalid("\"changes\" must be an object".into()))?;
                let replace = args
                    .get("replace_conflicting")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.ai_save(changes, replace)
            }
            "remove" => {
                let items = args
                    .get("items")
                    .and_then(Value::as_array)
                    .filter(|a| !a.is_empty())
                    .ok_or_else(|| Error::Invalid("\"items\" needs at least one item".into()))?;
                let tx = self.tx()?;
                let mut done = Vec::new();
                for (i, item) in items.iter().enumerate() {
                    done.push(self.ai_remove(item).map_err(|e| {
                        Error::Invalid(format!("item {}: {e}; nothing was removed", i + 1))
                    })?);
                }
                tx.commit()?;
                let summary = format!("removed {}", done.join("; "));
                Ok(ToolOutput {
                    text: (json!({ "removed": done })).to_string(),
                    changed: Some(summary),
                })
            }
            "rename" => {
                let what = self.ai_rename(args)?;
                Ok(ToolOutput {
                    text: (json!({ "done": what })).to_string(),
                    changed: Some(what),
                })
            }
            "who_to_ask" => self.ai_who_to_ask(arg(args, "about")?),
            "get_unit" => {
                let flag = |k: &str, d: bool| args.get(k).and_then(Value::as_bool).unwrap_or(d);
                self.ai_get_unit(
                    arg(args, "unit")?,
                    flag("sub_units", true),
                    flag("former", false),
                )
            }
            "intro_path" => {
                let to = self.resolve_person(arg(args, "to")?)?;
                let path = match args.get("from").and_then(Value::as_str).map(str::trim) {
                    Some(from) if !from.is_empty() => {
                        self.intro_path_between(self.resolve_person(from)?, to)?
                    }
                    _ => self.intro_path(to)?,
                };
                out(match path {
                    Some(p) => json!({
                        "steps": self.describe_path(&p)?,
                        "path": p.into_iter().map(|r| r.name).collect::<Vec<_>>(),
                    }),
                    None => {
                        json!({ "path": null, "note": "No chain of friendly relationships or shared teams connects them. Adding how people know each other helps." })
                    }
                })
            }
            other => Err(Error::Invalid(format!("unknown tool \"{other}\""))),
        }
    }

    /// A person by name: exact (ignoring case), else unique ignoring accents.
    fn resolve_person(&self, name: &str) -> Result<i64> {
        let people = self.list_people()?;
        if let Some(p) = people
            .iter()
            .find(|p| p.name.trim().eq_ignore_ascii_case(name.trim()))
        {
            return Ok(p.id);
        }
        let folded: Vec<_> = people
            .iter()
            .filter(|p| fold_name(&p.name) == fold_name(name))
            .collect();
        if let [p] = folded.as_slice() {
            return Ok(p.id);
        }
        let hits: Vec<String> = self
            .search(name, 5)?
            .people
            .into_iter()
            .map(|h| h.person.name)
            .collect();
        Err(Error::NotFound(if hits.is_empty() {
            format!("nobody called \"{name}\"")
        } else {
            format!(
                "nobody called \"{name}\"; did you mean {}?",
                hits.join(", ")
            )
        }))
    }

    /// A unit by path ("Acme / Payments") or by a name only one unit has.
    fn resolve_unit(&self, s: &str) -> Result<i64> {
        let units = self.list_org_units()?;
        let paths = unit_paths(&units);
        let want = s.split('/').map(fold_name).collect::<Vec<_>>().join(" / ");
        if let Some((&id, _)) = paths.iter().find(|(_, p)| fold_name(p) == want) {
            return Ok(id);
        }
        let by_name: Vec<i64> = units
            .iter()
            .filter(|u| fold_name(&u.name) == want)
            .map(|u| u.id)
            .collect();
        match by_name.as_slice() {
            [id] => Ok(*id),
            [] => Err(Error::NotFound(format!("no unit called \"{s}\""))),
            _ => Err(Error::Invalid(format!(
                "\"{s}\" matches several units; use the full path"
            ))),
        }
    }

    fn resolve_project(&self, s: &str) -> Result<crate::Project> {
        self.list_projects()?
            .into_iter()
            .find(|p| fold_name(&p.name) == fold_name(s))
            .ok_or_else(|| Error::NotFound(format!("no project called \"{s}\"")))
    }

    fn resolve_topic(&self, s: &str) -> Result<crate::Topic> {
        self.list_topics()?
            .into_iter()
            .find(|t| fold_name(&t.name) == fold_name(s))
            .ok_or_else(|| Error::NotFound(format!("no topic called \"{s}\"")))
    }

    /// Removes one item; returns what went, in words.
    fn ai_remove(&self, item: &Value) -> Result<String> {
        let what = arg(item, "what")?;
        let person = || -> Result<(i64, String)> {
            let id = self.resolve_person(arg(item, "person")?)?;
            Ok((id, self.person_ref(id)?.name))
        };
        let paths = || -> Result<std::collections::HashMap<i64, String>> {
            Ok(unit_paths(&self.list_org_units()?))
        };
        Ok(match what {
            "person" => {
                let (id, name) = person()?;
                self.delete_person(id)?;
                name
            }
            "unit" => {
                let id = self.resolve_unit(arg(item, "unit")?)?;
                let path = paths()?[&id].clone();
                self.delete_org_unit(id)?;
                format!("unit {path}")
            }
            "project" => {
                let p = self.resolve_project(arg(item, "project")?)?;
                self.delete_project(p.id)?;
                format!("project {}", p.name)
            }
            "topic" => {
                let t = self.resolve_topic(arg(item, "topic")?)?;
                self.delete_topic(t.id)?;
                format!("topic {}", t.name)
            }
            "unit_membership" => {
                let (id, name) = person()?;
                let unit = self.resolve_unit(arg(item, "unit")?)?;
                self.remove_membership(id, unit)?;
                format!("{name} from {}", paths()?[&unit])
            }
            "project_role" => {
                let (id, name) = person()?;
                let p = self.resolve_project(arg(item, "project")?)?;
                self.remove_project_member(p.id, id)?;
                format!("{name} from {}", p.name)
            }
            "relationship" => {
                let (a, an) = person()?;
                let b = self.resolve_person(arg(item, "with")?)?;
                let r = self
                    .relationship_between(a, b)?
                    .ok_or_else(|| Error::NotFound("no relationship between them".into()))?;
                self.delete_relationship(r.id)?;
                format!(
                    "the relationship between {an} and {}",
                    self.person_ref(b)?.name
                )
            }
            "skill" => {
                let (id, name) = person()?;
                let t = self.resolve_topic(arg(item, "topic")?)?;
                self.remove_person_topic(id, t.id)?;
                format!("{name}'s {}", t.name)
            }
            "log_entry" => {
                let (id, name) = person()?;
                let date = arg(item, "date")?;
                let text = item
                    .get("text")
                    .and_then(Value::as_str)
                    .map(fold_name)
                    .unwrap_or_default();
                let found: Vec<_> = self
                    .list_interactions(id)?
                    .into_iter()
                    .filter(|i| {
                        i.date == date && (text.is_empty() || fold_name(&i.summary).contains(&text))
                    })
                    .collect();
                match found.as_slice() {
                    [i] => {
                        self.delete_interaction(i.id)?;
                        format!("{name}'s log entry of {date}")
                    }
                    [] => {
                        return Err(Error::NotFound(format!(
                            "no log entry for {name} on {date}"
                        )))
                    }
                    _ => {
                        return Err(Error::Invalid(format!(
                            "{name} has several log entries on {date}; add text to pick one"
                        )))
                    }
                }
            }
            "interest" | "family_member" | "key_date" => {
                let (id, name) = person()?;
                let text = fold_name(arg(item, "text")?);
                let mut p = self.personal(id)?;
                let before = p.clone();
                match what {
                    "interest" => p.interests.retain(|x| fold_name(x) != text),
                    "family_member" => p.family.retain(|x| fold_name(&x.name) != text),
                    _ => p.dates.retain(|x| fold_name(&x.label) != text),
                }
                if p == before {
                    return Err(Error::NotFound(format!(
                        "{name} has no {} \"{}\"",
                        what.replace('_', " "),
                        arg(item, "text")?
                    )));
                }
                self.set_personal(id, &p)?;
                format!("{name}'s {} {}", what.replace('_', " "), arg(item, "text")?)
            }
            "field" => match self.ai_clear(item)? {
                Some(done) => done,
                None => {
                    return Err(Error::NotFound(format!(
                        "{} is already empty",
                        clear_subject(item)
                    )))
                }
            },
            other => return Err(Error::Invalid(format!("can't remove \"{other}\""))),
        })
    }

    /// Empties one field (a phone number, a role, a unit's link…), keeping
    /// everything else. Whose field it is comes from the keys present (see
    /// [`clear_kind`]). Returns what was cleared, or `None` if it was already
    /// empty.
    fn ai_clear(&self, item: &Value) -> Result<Option<String>> {
        let field = arg(item, "field")?;
        let kind = clear_kind(item)?;
        let allowed = CLEARABLE
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, f)| *f)
            .unwrap_or_default();
        if !allowed.contains(&field) {
            return Err(Error::Invalid(format!(
                "can't clear \"{field}\" of a {}; fields that can be cleared: {}",
                kind.replace('_', " "),
                allowed.join(", ")
            )));
        }
        let blank = |s: &Option<String>| s.as_deref().is_none_or(|s| s.trim().is_empty());
        let person = || -> Result<(i64, String)> {
            let id = self.resolve_person(arg(item, "person")?)?;
            Ok((id, self.person_ref(id)?.name))
        };
        Ok(Some(match kind {
            "person" => {
                let (id, name) = person()?;
                // `field` is one of CLEARABLE's column names, never user text.
                let cur: Option<String> = self.conn().query_row(
                    &format!("SELECT {field} FROM people WHERE id = ?1"),
                    [id],
                    |r| r.get(0),
                )?;
                if blank(&cur) {
                    return Ok(None);
                }
                let empty = if field == "notes" { "''" } else { "NULL" };
                self.conn().execute(
                    &format!(
                        "UPDATE people SET {field} = {empty},
                                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1"
                    ),
                    [id],
                )?;
                crate::fts::reindex_person(self.conn(), id)?;
                format!("{name}'s {field}")
            }
            "unit" => {
                let id = self.resolve_unit(arg(item, "unit")?)?;
                let u = self.get_org_unit(id)?;
                let mut input = crate::OrgUnitInput {
                    name: u.name,
                    kind: u.kind,
                    parent_id: u.parent_id,
                    notes: u.notes,
                    alias: u.alias,
                    description: u.description,
                    location: u.location,
                    link: u.link,
                    color: u.color,
                };
                let slot = match field {
                    "short_name" => &mut input.alias,
                    "description" => &mut input.description,
                    "location" => &mut input.location,
                    "link" => &mut input.link,
                    "color" => &mut input.color,
                    _ => &mut input.notes,
                };
                if slot.trim().is_empty() {
                    return Ok(None);
                }
                slot.clear();
                self.update_org_unit(id, &input)?;
                let path = unit_paths(&self.list_org_units()?)[&id].clone();
                format!("{path}'s {}", field.replace('_', " "))
            }
            "project" => {
                let p = self.resolve_project(arg(item, "project")?)?;
                if p.description.trim().is_empty() {
                    return Ok(None);
                }
                self.update_project(
                    p.id,
                    &crate::ProjectInput {
                        name: p.name.clone(),
                        description: String::new(),
                        ongoing: p.ongoing,
                        unit_ids: None,
                    },
                )?;
                format!("{}'s description", p.name)
            }
            "unit_membership" => {
                let (id, name) = person()?;
                let unit = self.resolve_unit(arg(item, "unit")?)?;
                let path = unit_paths(&self.list_org_units()?)[&unit].clone();
                let m = self
                    .person_memberships(id)?
                    .into_iter()
                    .find(|m| m.org_unit.id == unit)
                    .ok_or_else(|| Error::NotFound(format!("{name} isn't in {path}")))?;
                match field {
                    "role" if !blank(&m.role) => {
                        if m.until.is_none() {
                            crate::history::note_role_change(
                                self.conn(),
                                id,
                                Some(unit),
                                None,
                                m.role.as_deref(),
                                None,
                            )?;
                        }
                        self.conn().execute(
                            "UPDATE memberships SET role = NULL WHERE person_id = ?1 AND org_unit_id = ?2",
                            [id, unit],
                        )?;
                        crate::fts::reindex_person(self.conn(), id)?;
                    }
                    "since" if !blank(&m.since) => {
                        self.set_membership_period(id, unit, None, m.until.as_deref())?
                    }
                    "until" if !blank(&m.until) => {
                        self.set_membership_period(id, unit, m.since.as_deref(), None)?
                    }
                    _ => return Ok(None),
                }
                format!("{name}'s {field} in {path}")
            }
            "project_role" => {
                let (id, name) = person()?;
                let p = self.resolve_project(arg(item, "project")?)?;
                let r = self
                    .person_projects(id)?
                    .into_iter()
                    .find(|r| r.project.id == p.id)
                    .ok_or_else(|| Error::NotFound(format!("{name} isn't on {}", p.name)))?;
                match field {
                    "role" if !blank(&r.role) => {
                        if r.until.is_none() {
                            crate::history::note_role_change(
                                self.conn(),
                                id,
                                None,
                                Some(p.id),
                                r.role.as_deref(),
                                None,
                            )?;
                        }
                        self.conn().execute(
                            "UPDATE project_members SET role = NULL WHERE project_id = ?1 AND person_id = ?2",
                            [p.id, id],
                        )?;
                        crate::fts::reindex_person(self.conn(), id)?;
                    }
                    "since" if !blank(&r.since) => {
                        self.set_project_member_period(p.id, id, None, r.until.as_deref())?
                    }
                    "until" if !blank(&r.until) => {
                        self.set_project_member_period(p.id, id, r.since.as_deref(), None)?
                    }
                    _ => return Ok(None),
                }
                format!("{name}'s {field} on {}", p.name)
            }
            "relationship" => {
                let (a, an) = person()?;
                let b = self.resolve_person(arg(item, "with")?)?;
                let r = self
                    .relationship_between(a, b)?
                    .ok_or_else(|| Error::NotFound("no relationship between them".into()))?;
                if r.notes.trim().is_empty() {
                    return Ok(None);
                }
                self.upsert_relationship(&crate::RelationshipInput {
                    a_id: r.a.id,
                    b_id: r.b.id,
                    kind: r.kind,
                    sentiment: r.sentiment,
                    notes: String::new(),
                })?;
                format!("the notes on {an} and {}", self.person_ref(b)?.name)
            }
            _ => {
                // skill
                let (id, name) = person()?;
                let t = self.resolve_topic(arg(item, "topic")?)?;
                let s = self
                    .person_topics(id)?
                    .into_iter()
                    .find(|s| s.topic.id == t.id)
                    .ok_or_else(|| Error::NotFound(format!("{name} has no skill {}", t.name)))?;
                if s.note.trim().is_empty() {
                    return Ok(None);
                }
                self.set_person_topic(id, t.id, s.level, "")?;
                format!("{name}'s note on {}", t.name)
            }
        }))
    }

    fn ai_rename(&self, args: &Value) -> Result<String> {
        let what = arg(args, "what")?;
        let from = arg(args, "from")?;
        let to = args
            .get("to")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty());
        let need_to = || to.ok_or_else(|| Error::Invalid("\"to\" is required".into()));
        Ok(match what {
            "person" => {
                let id = self.resolve_person(from)?;
                let cur = self.get_person(id)?;
                let to = need_to()?;
                self.update_person(
                    id,
                    &crate::PersonInput {
                        name: to.into(),
                        title: None,
                        email: cur.email,
                        phone: cur.phone,
                        location: cur.location,
                        notes: cur.notes,
                    },
                )?;
                format!("renamed {} to {to}", cur.name)
            }
            "unit" => {
                let id = self.resolve_unit(from)?;
                let cur = self.get_org_unit(id)?;
                let parent = match args.get("parent").and_then(Value::as_str).map(str::trim) {
                    None => cur.parent_id,
                    Some("") => None,
                    Some(p) => Some(self.resolve_unit(p)?),
                };
                if to.is_none() && parent == cur.parent_id {
                    return Err(Error::Invalid("give \"to\", \"parent\" or both".into()));
                }
                self.update_org_unit(
                    id,
                    &crate::OrgUnitInput {
                        name: to.unwrap_or(&cur.name).into(),
                        kind: cur.kind,
                        parent_id: parent,
                        notes: cur.notes,
                        alias: cur.alias,
                        description: cur.description,
                        location: cur.location,
                        link: cur.link,
                        color: cur.color,
                    },
                )?;
                format!(
                    "unit {} is now {}",
                    from,
                    unit_paths(&self.list_org_units()?)[&id]
                )
            }
            "project" => {
                let p = self.resolve_project(from)?;
                let to = need_to()?;
                self.update_project(
                    p.id,
                    &crate::ProjectInput {
                        name: to.into(),
                        description: p.description,
                        ongoing: p.ongoing,
                        unit_ids: None,
                    },
                )?;
                format!("renamed project {} to {to}", p.name)
            }
            "topic" => {
                let t = self.resolve_topic(from)?;
                let to = need_to()?;
                self.rename_topic(t.id, to)?;
                format!("renamed topic {} to {to}", t.name)
            }
            "role" => format!(
                "renamed role {from} to {}",
                self.rename_role(from, need_to()?)?
            ),
            "interest" => format!(
                "renamed interest {from} to {}",
                self.rename_interest(from, need_to()?)?
            ),
            other => return Err(Error::Invalid(format!("can't rename \"{other}\""))),
        })
    }

    fn ai_overview(&self) -> Result<ToolOutput> {
        let units = self.list_org_units()?;
        let paths = unit_paths(&units);
        let mut unit_list: Vec<String> = units
            .iter()
            .map(|u| {
                let alias = if u.alias.is_empty() {
                    String::new()
                } else {
                    format!(", aka {}", u.alias)
                };
                format!("{} ({}{alias})", paths[&u.id], u.kind.as_str())
            })
            .collect();
        unit_list.sort_by_key(|s| fold_name(s));
        let people = self.list_people()?;
        let total = people.len();
        let listed: Vec<String> = people
            .into_iter()
            .take(OVERVIEW_PEOPLE)
            .map(|p| match p.title.filter(|t| !t.is_empty()) {
                Some(t) => format!("{} ({t})", p.name),
                None => p.name,
            })
            .collect();
        let names = |v: Vec<crate::RoleCount>| v.into_iter().map(|r| r.name).collect::<Vec<_>>();
        let me = match self.me()? {
            None => Value::Null,
            Some(p) => {
                let d = self.person_detail(p.id)?;
                json!({
                    "name": p.name,
                    "units": d.memberships.iter().filter(|m| m.until.is_none()).map(|m| json!({
                        "unit": paths[&m.org_unit.id], "role": m.role,
                        "type": (!m.kind.is_home()).then(|| m.kind.as_str()),
                    })).collect::<Vec<_>>(),
                    "projects": d.projects.iter().filter(|r| r.until.is_none()).map(|r| json!({
                        "project": r.project.name, "role": r.role,
                    })).collect::<Vec<_>>(),
                })
            }
        };
        let mut doc = json!({
            "me": me,
            "units": unit_list,
            "projects": self.list_projects()?.into_iter().map(|p| if p.ongoing { format!("{} (ongoing)", p.name) } else { p.name }).collect::<Vec<_>>(),
            "roles": names(self.list_roles()?),
            "topics": self.list_topics()?.into_iter().map(|t| t.name).collect::<Vec<_>>(),
            "interests": names(self.list_interests()?),
            "people": listed,
        });
        if total > OVERVIEW_PEOPLE {
            doc["note"] =
                format!("Showing {OVERVIEW_PEOPLE} of {total} people; use find for the rest.")
                    .into();
        }
        out(doc)
    }

    fn ai_get_unit(&self, name: &str, sub_units: bool, former: bool) -> Result<ToolOutput> {
        let root = self.resolve_unit(name)?;
        let units = self.list_org_units()?;
        let paths = unit_paths(&units);
        // The unit and its sub-units, depth first.
        let mut order = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            order.push(id);
            if sub_units || id == root {
                let mut kids: Vec<&crate::OrgUnit> =
                    units.iter().filter(|u| u.parent_id == Some(id)).collect();
                kids.sort_by_key(|u| std::cmp::Reverse(fold_name(&u.name)));
                stack.extend(kids.into_iter().map(|u| u.id));
            }
        }
        let rel = |id: i64| -> String {
            let p = &paths[&id];
            p.strip_prefix(&format!(
                "{}{}",
                paths[&root],
                crate::exchange::UNIT_PATH_SEP
            ))
            .unwrap_or(p)
            .to_string()
        };
        let mut members = Vec::new();
        let mut former_count = 0;
        let mut seen = HashSet::new();
        for &id in order.iter().filter(|&&id| id == root || sub_units) {
            for m in self.org_unit_members(id)? {
                if m.until.is_some() && !former {
                    former_count += 1;
                    continue;
                }
                seen.insert(m.person.id);
                members.push(json!({
                    "name": m.person.name,
                    "role": m.role,
                    "unit": (id != root).then(|| rel(id)),
                    "type": (!m.kind.is_home()).then(|| m.kind.as_str()),
                    "since": m.since,
                    "until": m.until,
                }));
            }
        }
        let u = self.get_org_unit(root)?;
        let mut v = json!({
            "unit": paths[&root],
            "kind": u.kind.as_str(),
            "short_name": u.alias,
            "description": u.description,
            "location": u.location,
            "link": u.link,
            "notes": u.notes,
            "sub_units": units.iter().filter(|x| x.parent_id == Some(root)).map(|x| x.name.clone()).collect::<Vec<_>>(),
            "projects": self.unit_projects(root)?.into_iter().map(|p| p.name).collect::<Vec<_>>(),
            "people_count": seen.len(),
            "members": members,
        });
        if former_count > 0 {
            v["former_members_not_listed"] = former_count.into();
        }
        out(v)
    }

    fn ai_find(&self, query: &str) -> Result<ToolOutput> {
        let r = self.search(query, 500)?;
        let units = self.list_org_units()?;
        let paths = unit_paths(&units);
        let total = r.people.len();
        let more = (total > FIND_PEOPLE).then(|| {
            format!("Showing {FIND_PEOPLE} of {}{} people; use a narrower query, or get_unit for everyone in a unit.", total, if total >= 500 { "+" } else { "" })
        });
        out(json!({
            "people_total": total,
            "people_note": more,
            "people": r.people.into_iter().take(FIND_PEOPLE).map(|h| json!({
                "name": h.person.name, "role": h.title, "match": plain(&h.snippet),
            })).collect::<Vec<_>>(),
            "units": r.org_units.into_iter().map(|u| paths.get(&u.id).cloned().unwrap_or(u.name)).collect::<Vec<_>>(),
            "projects": r.projects.into_iter().map(|p| p.name).collect::<Vec<_>>(),
            "topics": r.topics.into_iter().map(|t| t.name).collect::<Vec<_>>(),
            "roles": r.roles.into_iter().map(|t| t.name).collect::<Vec<_>>(),
            "interests": r.interests.into_iter().map(|t| t.name).collect::<Vec<_>>(),
        }))
    }

    fn ai_get_people(&self, names: &[&str]) -> Result<ToolOutput> {
        let mut ids = Vec::new();
        let mut missing = Vec::new();
        for n in names {
            match self.resolve_person(n) {
                Ok(id) => ids.push(id),
                Err(Error::NotFound(m)) => missing.push(m),
                Err(e) => return Err(e),
            }
        }
        let doc = self.export_people(&ids)?;
        let mut v = serde_json::to_value(&doc).unwrap();
        // Former colleagues are derived, not part of rapport/1: add them per person.
        if let Some(people) = v.get_mut("people").and_then(Value::as_array_mut) {
            for p in people.iter_mut() {
                let name = p.get("name").and_then(Value::as_str).unwrap_or_default();
                let Some(&id) = ids
                    .iter()
                    .find(|&&id| self.person_ref(id).map(|r| r.name == name).unwrap_or(false))
                else {
                    continue;
                };
                let former: Vec<String> = self
                    .colleagues(id)?
                    .into_iter()
                    .filter(|c| !c.current)
                    .map(|c| match c.until {
                        Some(u) => format!(
                            "{} ({}, until {})",
                            c.person.name,
                            c.unit,
                            crate::month_year(&u)
                        ),
                        None => format!("{} ({})", c.person.name, c.unit),
                    })
                    .collect();
                if !former.is_empty() {
                    p["former_colleagues"] = json!(former);
                }
            }
        }
        if let Some(o) = v.as_object_mut() {
            for k in ["exported_at", "units", "projects"] {
                o.remove(k);
            }
            if !missing.is_empty() {
                o.insert("not_found".into(), json!(missing));
            }
        }
        out(v)
    }

    fn ai_save(&self, changes: &Value, replace: bool) -> Result<ToolOutput> {
        let mut changes = changes.clone();
        if changes.get("format").is_none() {
            changes["format"] = crate::EXCHANGE_FORMAT.into();
        }
        let clears = take_nulls(&mut changes);
        let tx = self.tx()?;
        let report: ImportReport = self.apply_import(&changes.to_string(), replace)?;
        let mut cleared = Vec::new();
        for c in &clears {
            let done = self.ai_clear(c).map_err(|e| {
                Error::Invalid(format!(
                    "can't clear {}: {e}; nothing was saved",
                    clear_subject(c)
                ))
            })?;
            cleared.extend(done);
        }
        tx.commit()?;
        let added = counts_text(&report.added);
        let updated = counts_text(&report.updated);
        let summary = [
            (!added.is_empty()).then(|| format!("added {added}")),
            (!updated.is_empty()).then(|| format!("updated {updated}")),
            (!cleared.is_empty()).then(|| format!("cleared {}", cleared.join(", "))),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("; ");
        let mut v = json!({
            "saved": if summary.is_empty() { "nothing new".to_string() } else { summary.clone() },
        });
        if !report.conflicts.is_empty() {
            v["conflicts"] =
                json!(report.conflicts.iter().map(|c| json!({
                "about": c.subject, "field": c.field, "stored": c.current, "sent": c.incoming,
            })).collect::<Vec<_>>());
            v["conflicts_note"] = if replace {
                "These stored values were replaced."
            } else {
                "Stored values were kept. If the user confirms the new ones, save them again with replace_conflicting: true."
            }
            .into();
        }
        if !report.warnings.is_empty() {
            v["warnings"] = json!(report.warnings);
        }
        let mut o = out(v)?;
        o.changed = (!summary.is_empty()).then_some(summary);
        Ok(o)
    }

    fn ai_who_to_ask(&self, about: &str) -> Result<ToolOutput> {
        let units = self.list_org_units()?;
        let paths = unit_paths(&units);
        let mut targets: Vec<(String, Target)> = Vec::new();
        for t in self.list_topics()? {
            if mentions(about, &t.name) {
                targets.push((format!("topic {}", t.name), Target::Topic(t.id)));
            }
        }
        for p in self.list_projects()? {
            if mentions(about, &p.name) {
                targets.push((format!("project {}", p.name), Target::Project(p.id)));
            }
        }
        for u in &units {
            if mentions(about, &u.name)
                || mentions(about, &paths[&u.id])
                || (!u.alias.is_empty() && mentions(about, &u.alias))
            {
                targets.push((
                    format!("{} {}", u.kind.as_str(), paths[&u.id]),
                    Target::OrgUnit(u.id),
                ));
            }
        }
        let show = |c: Candidate| {
            json!({
                "name": c.person.name,
                "score": c.score,
                "why": c.reasons,
                "intro_path": c.intro_path.map(|p| p.into_iter().map(|r| r.name).collect::<Vec<_>>()),
            })
        };
        let mut listed: HashSet<i64> = HashSet::new();
        let mut matches = Vec::new();
        for (label, target) in targets {
            let found = self.who_to_ask(target, usize::MAX)?;
            listed.extend(found.iter().map(|c| c.person.id));
            matches.push(json!({
                "for": label, "total": found.len(),
                "people": found.into_iter().map(show).collect::<Vec<_>>(),
            }));
        }
        // Also people whose notes, log or skills mention it.
        let me = self.me_id()?;
        let mut mentioned = Vec::new();
        let mut not_shown = 0;
        for h in self.search(about, 500)?.people {
            if listed.contains(&h.person.id) || Some(h.person.id) == me {
                continue;
            }
            if mentioned.len() == MENTIONED {
                not_shown += 1;
                continue;
            }
            let path = if me.is_some() {
                self.intro_path(h.person.id)?
            } else {
                None
            };
            mentioned.push(json!({
                "name": h.person.name, "role": h.title, "match": plain(&h.snippet),
                "intro_path": path.map(|p| p.into_iter().map(|r| r.name).collect::<Vec<_>>()),
            }));
        }
        let mut v = json!({ "matches": matches, "also_mentioned": mentioned });
        if not_shown > 0 {
            v["also_mentioned_note"] =
                format!("{not_shown} more people mention it; use find to see them.").into();
        }
        if v["matches"].as_array().unwrap().is_empty() && mentioned_empty(&v) {
            v["note"] =
                "Nothing in Rapport matches. Try a topic, project or team name from overview."
                    .into();
        }
        if me.is_none() {
            v["intro_note"] =
                "No intro paths: the user hasn't marked themselves as \"me\" in Rapport.".into();
        }
        out(v)
    }
}

fn mentioned_empty(v: &Value) -> bool {
    v["also_mentioned"].as_array().is_none_or(|a| a.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_is_whole_word_and_accent_insensitive() {
        assert!(mentions("Who knows Kubernetes networking?", "kubernetes"));
        assert!(mentions("the Café app", "cafe app"));
        assert!(!mentions("Who knows Kubernetes?", "Kube"));
        assert!(mentions("Payments", "payments"));
    }

    #[test]
    fn tools_have_unique_names_and_resolvable_refs() {
        let tools = tools();
        let names: HashSet<&str> = tools
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.len(), 9);
        let save = tools
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == "save")
            .unwrap();
        assert!(save["inputSchema"]["$defs"]["person"].is_object());
        assert!(save["inputSchema"]["properties"]["changes"]["properties"]["people"].is_object());
    }
}
