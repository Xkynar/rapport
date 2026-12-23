mod common;

use common::*;
use rapport_core::*;
use serde_json::{json, Value};

fn call(v: &Vault, tool: &str, args: Value) -> (Value, Option<String>) {
    let o = v.assistant_call(tool, &args).unwrap();
    (serde_json::from_str(&o.text).unwrap(), o.changed)
}

/// "Add GuyA who loves golf, in Team X, on project B. I dislike him but Sara likes him."
#[test]
fn an_assistant_adds_a_person_with_unit_project_and_feelings() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Nina");
    v.set_me(me).unwrap();
    let sara = person(v, "Sara Lopes");
    rel(v, me, sara, 2);
    let acme = unit(v, "Acme", OrgKind::Company, None);
    unit(v, "Team X", OrgKind::Team, Some(acme));

    let (o, _) = call(v, "overview", json!({}));
    assert_eq!(o["me"]["name"], "Nina");
    assert_eq!(
        o["units"],
        json!(["Acme (company)", "Acme / Team X (team)"])
    );

    let (saved, changed) = call(
        v,
        "save",
        json!({ "changes": {
            "people": [{
                "name": "Guy Almeida",
                "units": [{ "unit": "Team X", "role": "Developer" }],
                "projects": [{ "project": "Project B" }],
                "interests": ["Golf"]
            }],
            "relationships": [
                { "between": ["Nina", "Guy Almeida"], "feeling": -1, "notes": "I find him hard to work with" },
                { "between": ["Sara Lopes", "Guy Almeida"], "feeling": 1 }
            ]
        }}),
    );
    assert_eq!(saved["saved"], "added 1 person, 1 unit membership, 1 project, 1 project role, 2 relationships, 1 personal detail");
    assert!(changed.is_some());

    let (got, _) = call(
        v,
        "get_people",
        json!({ "names": ["guy almeida", "Nobody"] }),
    );
    let guy = &got["people"][0];
    assert_eq!(guy["units"][0]["unit"], "Acme / Team X");
    assert_eq!(guy["units"][0]["role"], "Developer");
    assert_eq!(guy["interests"], json!(["Golf"]));
    assert_eq!(got["relationships"].as_array().unwrap().len(), 2);
    assert!(got["not_found"][0].as_str().unwrap().contains("Nobody"));

    // Who to ask about project B: Guy, introduced by Sara since Nina dislikes him.
    let (w, _) = call(
        v,
        "who_to_ask",
        json!({ "about": "Who can explain the Project B rollout?" }),
    );
    let first = &w["matches"][0];
    assert_eq!(first["for"], "project Project B");
    assert_eq!(first["people"][0]["name"], "Guy Almeida");
    assert_eq!(
        first["people"][0]["intro_path"],
        json!(["Nina", "Sara Lopes", "Guy Almeida"])
    );

    let (p, _) = call(
        v,
        "intro_path",
        json!({ "to": "Guy Almeida", "from": "Sara Lopes" }),
    );
    assert_eq!(p["path"], json!(["Sara Lopes", "Guy Almeida"]));

    let (found, _) = call(v, "find", json!({ "query": "golf" }));
    assert_eq!(found["interests"], json!(["Golf"]));
}

#[test]
fn differing_values_are_kept_until_the_assistant_confirms() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    unit(v, "Payments", OrgKind::Team, Some(acme));
    let change = |role: &str| json!({ "people": [{ "name": "Ana", "units": [{ "unit": "Payments", "role": role }] }] });
    call(v, "save", json!({ "changes": change("Developer") }));

    let (r, changed) = call(v, "save", json!({ "changes": change("Tech lead") }));
    assert_eq!(r["conflicts"][0]["stored"], "Developer");
    assert_eq!(r["saved"], "nothing new");
    assert!(changed.is_none());

    let (r, _) = call(
        v,
        "save",
        json!({ "changes": change("Tech lead"), "replace_conflicting": true }),
    );
    assert_eq!(r["saved"], "updated 1 unit membership");
    let (got, _) = call(v, "get_people", json!({ "names": ["Ana"] }));
    assert_eq!(got["people"][0]["units"][0]["role"], "Tech lead");
}

#[test]
fn bad_calls_explain_themselves() {
    let f = new_vault();
    let v = &f.vault;
    for (tool, args) in [
        ("nope", json!({})),
        ("find", json!({})),
        ("save", json!({ "changes": "x" })),
        ("save", json!({ "changes": { "format": "other/9" } })),
        ("intro_path", json!({ "to": "Ghost" })),
    ] {
        let e = v.assistant_call(tool, &args).unwrap_err().to_string();
        assert!(!e.is_empty(), "{tool}");
    }
    let (w, _) = call(v, "who_to_ask", json!({ "about": "quantum" }));
    assert!(w["note"].is_string());
}

#[test]
fn an_assistant_can_rename_move_and_remove_after_asking() {
    let f = new_vault();
    let v = &f.vault;
    call(
        v,
        "save",
        json!({ "changes": {
            "units": [{ "name": "Acme", "kind": "company", "units": [
                { "name": "Eng", "kind": "department", "units": [{ "name": "Payments", "kind": "team" }] },
                { "name": "Sales", "kind": "department" }
            ] }],
            "people": [
                { "name": "Guy", "units": [{ "unit": "Payments", "role": "Dev" }], "projects": [{ "project": "Billing" }],
                  "skills": [{ "topic": "Rust", "level": 2 }], "interests": ["Golf", "Chess"],
                  "log": [{ "date": "2026-12-01", "summary": "Coffee" }, { "date": "2026-12-01", "summary": "Demo" }] },
                { "name": "Sara" }
            ],
            "relationships": [{ "between": ["Guy", "Sara"], "feeling": 1 }]
        }}),
    );

    // Renames and moves.
    let (r, changed) = call(
        v,
        "rename",
        json!({ "what": "person", "from": "guy", "to": "Guy Almeida" }),
    );
    assert_eq!(r["done"], "renamed Guy to Guy Almeida");
    assert!(changed.is_some());
    call(
        v,
        "rename",
        json!({ "what": "role", "from": "Dev", "to": "Developer" }),
    );
    let (r, _) = call(
        v,
        "rename",
        json!({ "what": "unit", "from": "Payments", "parent": "Acme / Sales" }),
    );
    assert_eq!(r["done"], "unit Payments is now Acme / Sales / Payments");
    let (got, _) = call(v, "get_people", json!({ "names": ["Guy Almeida"] }));
    assert_eq!(
        got["people"][0]["units"][0]["unit"],
        "Acme / Sales / Payments"
    );
    assert_eq!(got["people"][0]["units"][0]["role"], "Developer");

    // A batch with a bad item removes nothing.
    let e = v
        .assistant_call(
            "remove",
            &json!({ "items": [
                { "what": "interest", "person": "Guy Almeida", "text": "golf" },
                { "what": "log_entry", "person": "Guy Almeida", "date": "2026-12-01" }
            ]}),
        )
        .unwrap_err()
        .to_string();
    assert!(e.contains("item 2") && e.contains("several"), "{e}");
    let (got, _) = call(v, "get_people", json!({ "names": ["Guy Almeida"] }));
    assert_eq!(got["people"][0]["interests"], json!(["Chess", "Golf"]));

    let (r, changed) = call(
        v,
        "remove",
        json!({ "items": [
            { "what": "interest", "person": "Guy Almeida", "text": "golf" },
            { "what": "log_entry", "person": "Guy Almeida", "date": "2026-12-01", "text": "demo" },
            { "what": "skill", "person": "Guy Almeida", "topic": "rust" },
            { "what": "project_role", "person": "Guy Almeida", "project": "Billing" },
            { "what": "relationship", "person": "Sara", "with": "Guy Almeida" },
            { "what": "unit_membership", "person": "Guy Almeida", "unit": "Payments" }
        ]}),
    );
    assert_eq!(r["removed"].as_array().unwrap().len(), 6);
    assert!(changed
        .unwrap()
        .starts_with("removed Guy Almeida's interest golf"));
    let (got, _) = call(v, "get_people", json!({ "names": ["Guy Almeida"] }));
    let guy = &got["people"][0];
    assert_eq!(guy["interests"], json!(["Chess"]));
    assert_eq!(guy["log"].as_array().unwrap().len(), 1);
    for k in ["skills", "projects", "units"] {
        assert!(guy.get(k).is_none(), "empty {k} is left out");
    }
    assert!(got.get("relationships").is_none());

    call(
        v,
        "remove",
        json!({ "items": [
            { "what": "person", "person": "Guy Almeida" },
            { "what": "unit", "unit": "Acme / Eng" },
            { "what": "project", "project": "billing" }
        ]}),
    );
    let (o, _) = call(v, "overview", json!({}));
    assert_eq!(o["people"], json!(["Sara"]));
    assert!(o.get("projects").is_none());
    assert!(!o["units"].to_string().contains("Eng"));
}

/// "Who is on my team?" in one or two calls, with nothing silently cut off.
#[test]
fn whole_teams_in_one_call_and_no_silent_caps() {
    let f = new_vault();
    let v = &f.vault;
    let mut people = vec![
        json!({ "name": "Nina", "units": [{ "unit": "Acme / Falcon", "role": "Lead" }], "projects": [{ "project": "Storefront", "role": "Owner" }] }),
    ];
    for i in 1..=12 {
        people.push(json!({ "name": format!("Dev {i:02}"), "units": [{ "unit": "Acme / Falcon", "role": "Developer" }], "projects": [{ "project": "Storefront" }] }));
    }
    people.push(
        json!({ "name": "Ivo", "units": [{ "unit": "Acme / Falcon / Mobile", "role": "iOS" }] }),
    );
    people
        .push(json!({ "name": "Old", "units": [{ "unit": "Acme / Falcon", "until": "2025-01" }] }));
    call(
        v,
        "save",
        json!({ "changes": {
            "me": "Nina",
            "units": [{ "name": "Acme", "kind": "company", "units": [{ "name": "Falcon", "kind": "team", "units": [{ "name": "Mobile", "kind": "team" }] }] }],
            "people": people,
        }}),
    );

    // overview says which units and projects are mine.
    let (o, _) = call(v, "overview", json!({}));
    assert_eq!(
        o["me"]["units"],
        json!([{ "unit": "Acme / Falcon", "role": "Lead" }])
    );
    assert_eq!(
        o["me"]["projects"],
        json!([{ "project": "Storefront", "role": "Owner" }])
    );

    // get_unit: everyone, sub-unit members marked, former ones counted.
    let (u, _) = call(v, "get_unit", json!({ "unit": "Falcon" }));
    assert_eq!(u["unit"], "Acme / Falcon");
    assert_eq!(u["people_count"], 14);
    assert_eq!(u["members"].as_array().unwrap().len(), 14);
    assert!(u["members"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["name"] == "Ivo" && m["unit"] == "Mobile"));
    assert_eq!(u["former_members_not_listed"], 1);
    assert_eq!(u["sub_units"], json!(["Mobile"]));
    let (u, _) = call(
        v,
        "get_unit",
        json!({ "unit": "Acme / Falcon", "sub_units": false, "former": true }),
    );
    assert_eq!(u["people_count"], 14, "13 current + Old, without Ivo");
    assert!(u["members"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["name"] == "Old" && m["until"] == "2025-01"));

    // who_to_ask lists every member of the unit and of the project.
    let (w, _) = call(v, "who_to_ask", json!({ "about": "Storefront" }));
    assert_eq!(w["matches"][0]["total"], 13);
    assert_eq!(w["matches"][0]["people"].as_array().unwrap().len(), 13);

    // find says how many there are when it shows fewer.
    let (fd, _) = call(v, "find", json!({ "query": "developer" }));
    assert_eq!(fd["people_total"], 12);
    assert!(fd.get("people_note").is_none());

    // No empty fields in answers.
    let (got, _) = call(v, "get_people", json!({ "names": ["Ivo"] }));
    let text = got.to_string();
    for empty in ["[]", "null", "\"\""] {
        assert!(!text.contains(empty), "{empty} in {text}");
    }
}

/// "Remove X's phone number": null in save empties a field, left out keeps it.
#[test]
fn an_assistant_can_clear_fields_with_null_or_remove() {
    let f = new_vault();
    let v = &f.vault;
    call(
        v,
        "save",
        json!({ "changes": {
            "units": [{ "name": "Acme", "kind": "company", "units": [
                { "name": "Payments", "short_name": "PAY", "link": "https://wiki/pay", "notes": "busy" }
            ] }],
            "projects": [{ "name": "Billing", "description": "Invoices" }],
            "people": [
                { "name": "Guy", "email": "guy@acme.test", "phone": "+351 900", "location": "Lisbon", "notes": "Likes tea",
                  "units": [{ "unit": "Payments", "role": "Dev", "since": "2024-01", "until": "2026-06" }],
                  "projects": [{ "project": "Billing", "role": "Owner", "since": "2025-02" }],
                  "skills": [{ "topic": "Rust", "level": 2, "note": "wrote the parser" }] },
                { "name": "Sara" }
            ],
            "relationships": [{ "between": ["Guy", "Sara"], "feeling": 1, "notes": "old friends" }]
        }}),
    );

    // "" and left-out fields stay; nulls clear, in one save with other changes.
    let (r, changed) = call(
        v,
        "save",
        json!({ "changes": {
            "units": [{ "name": "Acme", "units": [{ "name": "Payments", "link": null, "short_name": "" }] }],
            "projects": [{ "name": "Billing", "description": null }],
            "people": [{ "name": "guy", "phone": null, "email": "", "notes": null, "interests": ["Golf"],
                         "units": [{ "unit": "Payments", "until": null, "role": null }],
                         "projects": [{ "project": "Billing", "since": null }],
                         "skills": [{ "topic": "Rust", "level": 2, "note": null }] }],
            "relationships": [{ "between": ["Sara", "Guy"], "feeling": 1, "notes": null }]
        }}),
    );
    let saved = r["saved"].as_str().unwrap();
    assert!(
        saved.contains(
            "cleared Acme / Payments's link, Billing's description, Guy's phone, Guy's notes"
        ),
        "{saved}"
    );
    assert!(
        saved.contains("Guy's until in Acme / Payments")
            && saved.contains("Guy's role in Acme / Payments"),
        "{saved}"
    );
    assert!(changed.unwrap().contains("cleared"));

    let (got, _) = call(v, "get_people", json!({ "names": ["Guy"] }));
    let guy = &got["people"][0];
    assert!(guy.get("phone").is_none() && guy.get("notes").is_none());
    assert_eq!(guy["email"], "guy@acme.test");
    assert_eq!(guy["location"], "Lisbon");
    assert_eq!(guy["interests"], json!(["Golf"]));
    let m = &guy["units"][0];
    assert!(m.get("until").is_none() && m.get("role").is_none(), "{m}");
    assert_eq!(m["since"], "2024-01");
    let p = &guy["projects"][0];
    assert!(p.get("since").is_none());
    assert_eq!(p["role"], "Owner");
    assert!(guy["skills"][0].get("note").is_none());
    assert_eq!(guy["skills"][0]["level"], 2);
    assert!(got["relationships"][0].get("notes").is_none());
    let u = v
        .list_org_units()
        .unwrap()
        .into_iter()
        .find(|u| u.name == "Payments")
        .unwrap();
    assert_eq!(
        (u.link.as_str(), u.alias.as_str(), u.notes.as_str()),
        ("", "PAY", "busy")
    );
    assert_eq!(v.list_projects().unwrap()[0].description, "");

    // Clearing what is already empty is fine in save, and says nothing changed.
    let (r, changed) = call(
        v,
        "save",
        json!({ "changes": { "people": [{ "name": "Guy", "phone": null }] } }),
    );
    assert_eq!(r["saved"], "nothing new");
    assert!(changed.is_none());

    // remove can do it too, all or nothing.
    let e = v
        .assistant_call(
            "remove",
            &json!({ "items": [
                { "what": "field", "person": "Guy", "field": "email" },
                { "what": "field", "person": "Guy", "field": "phone" }
            ]}),
        )
        .unwrap_err()
        .to_string();
    assert!(e.contains("item 2") && e.contains("already empty"), "{e}");
    let (r, _) = call(
        v,
        "remove",
        json!({ "items": [
            { "what": "field", "person": "Guy", "field": "email" },
            { "what": "field", "unit": "Payments", "field": "short_name" },
            { "what": "field", "person": "Guy", "project": "Billing", "field": "role" }
        ]}),
    );
    assert_eq!(
        r["removed"],
        json!([
            "Guy's email",
            "Acme / Payments's short name",
            "Guy's role on Billing"
        ])
    );
    let (got, _) = call(v, "get_people", json!({ "names": ["Guy"] }));
    assert!(got["people"][0].get("email").is_none());
    assert!(got["people"][0]["projects"][0].get("role").is_none());

    // Unknown fields and bad saves explain themselves and change nothing.
    let e = v
        .assistant_call(
            "remove",
            &json!({ "items": [{ "what": "field", "person": "Guy", "field": "name" }] }),
        )
        .unwrap_err()
        .to_string();
    assert!(e.contains("title, email, phone, location, notes"), "{e}");
    let e = v
        .assistant_call(
            "save",
            &json!({ "changes": { "people": [{ "name": "Guy", "location": null, "units": [{ "unit": "Nowhere", "role": null }] }] } }),
        )
        .unwrap_err()
        .to_string();
    assert!(e.contains("nothing was saved"), "{e}");
    let (got, _) = call(v, "get_people", json!({ "names": ["Guy"] }));
    assert_eq!(got["people"][0]["location"], "Lisbon");
}

#[test]
fn the_save_schema_allows_null_where_a_field_can_be_cleared() {
    let tools = tools_list();
    let save = tools.iter().find(|t| t["name"] == "save").unwrap();
    let defs = &save["inputSchema"]["$defs"];
    assert_eq!(
        defs["person"]["properties"]["phone"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(
        defs["unit"]["properties"]["link"]["type"],
        json!(["string", "null"])
    );
    assert_eq!(defs["person"]["properties"]["name"]["type"], "string");
    assert!(defs["person"]["properties"]["notes"]["description"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("null clears"));
}

fn tools_list() -> Vec<Value> {
    rapport_core::assistant::tools().as_array().unwrap().clone()
}
