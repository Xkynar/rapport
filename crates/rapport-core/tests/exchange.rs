//! JSON export / import: a round trip, merging, conflicts and the preview.
mod common;

use common::*;
use rapport_core::*;

const EXAMPLE: &str = include_str!("../../../docs/llm/example.json");

fn names(v: &Vault) -> Vec<String> {
    let mut n: Vec<String> = v
        .list_people()
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    n.sort();
    n
}

#[test]
fn the_example_imports_into_an_empty_vault() {
    let f = new_vault();
    let v = &f.vault;
    let r = v.apply_import(EXAMPLE, false).unwrap();
    assert!(r.applied);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    assert!(r.conflicts.is_empty(), "{:?}", r.conflicts);
    assert_eq!(r.added.units, 7);
    assert_eq!(r.added.people, 3);
    assert_eq!(r.added.memberships, 5);
    assert_eq!(r.added.projects, 2);
    assert_eq!(r.added.relationships, 2);
    assert_eq!(names(v), ["Ana Ribeiro", "Rui Costa", "Tomás Silva"]);
    assert_eq!(v.me().unwrap().unwrap().name, "Tomás Silva");

    let ana = v
        .list_people()
        .unwrap()
        .into_iter()
        .find(|p| p.name == "Ana Ribeiro")
        .unwrap();
    // Headline is the role in her current home unit.
    assert_eq!(ana.title.as_deref(), Some("Tech lead"));
    let d = v.person_detail(ana.id).unwrap();
    let past = d
        .memberships
        .iter()
        .find(|m| m.org_unit.name == "Platform")
        .unwrap();
    assert_eq!(past.until.as_deref(), Some("2021-03"));
    assert_eq!(d.topics.len(), 2);
    assert_eq!(d.interactions.len(), 1);
    assert_eq!(d.personal.interests, ["Cycling", "Jazz"]);
    assert_eq!(d.personal.family[0].birth_year, Some(2019));
    assert!(d
        .person
        .notes
        .ends_with("- Training for the Porto marathon"));
    assert_eq!(r.added.personal, 4);

    // A bare unit name resolves when it is unique.
    let rui = v
        .list_people()
        .unwrap()
        .into_iter()
        .find(|p| p.name == "Rui Costa")
        .unwrap();
    let ext = v
        .person_memberships(rui.id)
        .unwrap()
        .into_iter()
        .find(|m| m.org_unit.name == "Payments")
        .unwrap();
    assert_eq!(ext.kind, MembershipKind::External);
    assert_eq!(v.employer_of(rui.id).unwrap().as_deref(), Some("NWC"));
}

#[test]
fn export_then_import_reproduces_the_vault() {
    let a = new_vault();
    a.vault.apply_import(EXAMPLE, false).unwrap();
    let json = a.vault.export_json().unwrap();

    let b = new_vault();
    let r = b.vault.apply_import(&json, false).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let mut again = b.vault.export_doc().unwrap();
    let mut first = a.vault.export_doc().unwrap();
    again.exported_at = None;
    first.exported_at = None;
    assert_eq!(again, first);

    // Importing your own export changes nothing.
    let r = a.vault.apply_import(&json, false).unwrap();
    assert_eq!(r.added, ImportCounts::default());
    assert_eq!(r.updated, ImportCounts::default());
    assert!(r.conflicts.is_empty(), "{:?}", r.conflicts);
}

#[test]
fn preview_changes_nothing() {
    let f = new_vault();
    let r = f.vault.preview_import(EXAMPLE, false).unwrap();
    assert!(!r.applied);
    assert_eq!(r.added.people, 3);
    assert!(f.vault.list_people().unwrap().is_empty());
    assert!(f.vault.list_org_units().unwrap().is_empty());
    // And the vault still works afterwards.
    person(&f.vault, "Bo");
    assert_eq!(names(&f.vault), ["Bo"]);
}

#[test]
fn merge_fills_blanks_and_reports_conflicts() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    let pay = unit(v, "Payments", OrgKind::Team, Some(acme));
    let ana = person(v, "Ana Ribeiro");
    v.add_membership(ana, pay, Some("Engineer".into())).unwrap();
    v.update_person(
        ana,
        &PersonInput {
            email: Some("ana@old.example".into()),
            ..PersonInput::named("Ana Ribeiro")
        },
    )
    .unwrap();

    let json = r#"{
      "format": "rapport/1",
      "people": [{
        "name": "ana ribeiro",
        "email": "ana@new.example",
        "phone": "+351 900 000 000",
        "units": [{ "unit": "Acme / Payments", "role": "Tech lead", "since": "2021-03" }]
      }]
    }"#;
    let r = v.preview_import(json, false).unwrap();
    assert_eq!(r.added.people, 0, "matched by name, case-insensitively");
    assert_eq!(r.updated.people, 1);
    let fields: Vec<_> = r
        .conflicts
        .iter()
        .map(|c| (c.field.as_str(), c.current.as_str(), c.incoming.as_str()))
        .collect();
    assert_eq!(
        fields,
        [
            ("email", "ana@old.example", "ana@new.example"),
            ("role", "Engineer", "Tech lead")
        ]
    );

    v.apply_import(json, false).unwrap();
    let p = v.get_person(ana).unwrap();
    assert_eq!(
        p.email.as_deref(),
        Some("ana@old.example"),
        "conflicts are kept without overwrite"
    );
    assert_eq!(
        p.phone.as_deref(),
        Some("+351 900 000 000"),
        "blanks are filled"
    );
    let m = &v.person_memberships(ana).unwrap()[0];
    assert_eq!(m.role.as_deref(), Some("Engineer"));
    assert_eq!(m.since.as_deref(), Some("2021-03"));

    let r = v.apply_import(json, true).unwrap();
    assert!(r.overwrite);
    assert_eq!(
        v.get_person(ana).unwrap().email.as_deref(),
        Some("ana@new.example")
    );
    assert_eq!(
        v.person_memberships(ana).unwrap()[0].role.as_deref(),
        Some("Tech lead")
    );
}

#[test]
fn warnings_for_duplicates_unknown_units_and_bad_entries() {
    let f = new_vault();
    let v = &f.vault;
    let a = unit(v, "Acme", OrgKind::Company, None);
    let b = unit(v, "Globex", OrgKind::Company, None);
    unit(v, "Payments", OrgKind::Team, Some(a));
    unit(v, "Payments", OrgKind::Team, Some(b));
    person(v, "Tomás Silva");

    let json = r#"{
      "people": [
        { "name": "Tomas  Silva" },
        { "name": "Bo", "units": [{ "unit": "Payments" }, { "unit": "Nowhere" }],
          "skills": [{ "topic": "Go", "level": 7 }],
          "log": [{ "date": "last week", "summary": "?" }] }
      ],
      "relationships": [{ "between": ["Bo", "Ghost"], "feeling": 1 }]
    }"#;
    let r = v.apply_import(json, false).unwrap();
    let w = r.warnings.join("\n");
    assert!(w.contains("may be the same person as Tomás Silva"), "{w}");
    assert!(w.contains("matches several units"), "{w}");
    assert!(w.contains("unknown unit \"Nowhere\""), "{w}");
    assert!(w.contains("level must be"), "{w}");
    assert!(w.contains("last week"), "{w}");
    assert!(w.contains("Ghost"), "{w}");
    assert_eq!(r.added.people, 2);
    assert_eq!(r.added.memberships, 0);
}

#[test]
fn rejects_other_formats_and_broken_json() {
    let f = new_vault();
    let e = f
        .vault
        .preview_import(r#"{"format":"rapport/9"}"#, false)
        .unwrap_err();
    assert!(e.to_string().contains("unsupported format"), "{e}");
    let e = f.vault.preview_import("{ nope", false).unwrap_err();
    assert!(e.to_string().contains("isn't a Rapport JSON file"), "{e}");
}

#[test]
fn bad_relationships_are_skipped_with_a_warning() {
    let f = new_vault();
    let json = r#"{ "people": [{ "name": "Bo" }, { "name": "Cy" }],
      "relationships": [{ "between": ["Bo", "bo"], "feeling": 1 }, { "between": ["Bo", "Cy"], "feeling": 5 }] }"#;
    let r = f.vault.apply_import(json, false).unwrap();
    assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
    assert_eq!(r.added.relationships, 0);
    assert_eq!(r.added.people, 2);
}

#[test]
fn json_wrapped_in_an_ai_note_or_fence_still_imports() {
    let f = new_vault();
    let text = "I couldn't reach the directory, so this is from the wiki.\n```json\n{\"format\": \"rapport/1\", \"people\": [{\"name\": \"Ana\"}]}\n```\n";
    let r = f.vault.apply_import(text, false).unwrap();
    assert_eq!(r.added.people, 1);
}

#[test]
fn project_teams_and_ongoing_round_trip_and_old_product_kind_imports() {
    let f = new_vault();
    let v = &f.vault;
    let doc = r#"{"format":"rapport/1","units":[{"name":"Acme","kind":"company","units":[{"name":"Core","kind":"team"}]}],
        "projects":[{"name":"Checkout","kind":"product","teams":["Acme / Core"]},{"name":"Revamp","teams":["Core","Nope"]}],
        "people":[],"relationships":[]}"#;
    let r = v.apply_import(doc, false).unwrap();
    assert!(
        r.warnings.iter().any(|w| w.contains("Nope")),
        "{:?}",
        r.warnings
    );
    let ps = v.list_projects().unwrap();
    let core = v
        .list_org_units()
        .unwrap()
        .into_iter()
        .find(|u| u.name == "Core")
        .unwrap()
        .id;
    assert!(ps[0].ongoing && ps[0].unit_ids == vec![core]);
    assert!(!ps[1].ongoing && ps[1].unit_ids == vec![core]);

    let out = v.export_doc().unwrap();
    assert_eq!(out.projects[0].teams, vec!["Acme / Core".to_string()]);
    assert_eq!(out.projects[0].ongoing, Some(true));
    let g = new_vault();
    g.vault
        .apply_import(&v.export_json().unwrap(), false)
        .unwrap();
    assert_eq!(g.vault.list_projects().unwrap()[0].unit_ids.len(), 1);
}

/// Files saved before v0.12 have "remember" lists; they land in the notes,
/// once, without a conflict.
#[test]
fn old_things_to_remember_import_into_notes() {
    let f = new_vault();
    let v = &f.vault;
    let doc = r#"{"format":"rapport/1","units":[],"projects":[],"relationships":[],
        "people":[{"name":"Ana","notes":"Sharp.","remember":["Training for a marathon"," ","Likes jazz"]}]}"#;
    v.apply_import(doc, false).unwrap();
    let notes = |v: &Vault| v.list_people().unwrap()[0].notes.clone();
    assert_eq!(
        notes(v),
        "Sharp.\n\n- Training for a marathon\n- Likes jazz"
    );

    // Again: nothing new, and no conflict over the notes.
    let r = v.apply_import(doc, false).unwrap();
    assert!(r.conflicts.is_empty(), "{:?}", r.conflicts);
    assert_eq!(
        notes(v),
        "Sharp.\n\n- Training for a marathon\n- Likes jazz"
    );
    assert!(v.search("marathon", 5).unwrap().people.len() == 1);
    assert!(!v.export_json().unwrap().contains("remember"));
}
