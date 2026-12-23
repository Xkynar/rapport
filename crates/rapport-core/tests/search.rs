mod common;

use common::*;
use rapport_core::*;

fn hit_names(v: &Vault, q: &str) -> Vec<String> {
    v.search(q, 50)
        .unwrap()
        .people
        .into_iter()
        .map(|h| h.person.name)
        .collect()
}

#[test]
fn finds_people_by_name_prefix_title_and_notes() {
    let f = new_vault();
    let v = &f.vault;
    v.create_person(&PersonInput {
        name: "Margaret Hamilton".into(),
        title: Some("Flight software lead".into()),
        notes: "Knows Apollo guidance inside out".into(),
        ..Default::default()
    })
    .unwrap();
    person(v, "Hedy Lamarr");

    assert_eq!(hit_names(v, "marg"), ["Margaret Hamilton"]);
    assert_eq!(hit_names(v, "flight"), ["Margaret Hamilton"]);
    assert_eq!(hit_names(v, "apollo guid"), ["Margaret Hamilton"]);
    assert!(
        hit_names(v, "apollo hedy").is_empty(),
        "all terms must match"
    );
}

#[test]
fn finds_people_by_team_project_topic_and_log() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "Ada");
    let b = person(v, "Bob");
    v.add_membership(a, unit(v, "Payments Platform", OrgKind::Team, None), None)
        .unwrap();
    v.add_project_member(project(v, "Orion"), b, Some("tech lead".into()))
        .unwrap();
    let k8s = v.topic_by_name("Kubernetes").unwrap();
    v.set_person_topic(b, k8s.id, 2, "").unwrap();
    v.add_interaction(&InteractionInput {
        person_id: a,
        date: "2026-02-02".into(),
        kind: "lunch".into(),
        summary: "talked about the budget".into(),
    })
    .unwrap();

    assert_eq!(hit_names(v, "payments"), ["Ada"]);
    assert_eq!(hit_names(v, "orion"), ["Bob"]);
    assert_eq!(hit_names(v, "tech lead"), ["Bob"]);
    assert_eq!(hit_names(v, "kube"), ["Bob"]);
    assert_eq!(hit_names(v, "budget"), ["Ada"]);
}

#[test]
fn index_follows_renames_and_deletes() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "Ada");
    let team = unit(v, "Falcon", OrgKind::Team, None);
    v.add_membership(a, team, None).unwrap();
    let t = v.topic_by_name("Erlang").unwrap();
    v.set_person_topic(a, t.id, 1, "").unwrap();
    assert_eq!(hit_names(v, "falcon"), ["Ada"]);

    v.update_org_unit(
        team,
        &OrgUnitInput {
            name: "Osprey".into(),
            kind: OrgKind::Team,
            parent_id: None,
            notes: String::new(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(hit_names(v, "falcon").is_empty());
    assert_eq!(hit_names(v, "osprey"), ["Ada"]);

    v.rename_topic(t.id, "Elixir").unwrap();
    assert!(hit_names(v, "erlang").is_empty());
    assert_eq!(hit_names(v, "elixir"), ["Ada"]);

    v.remove_membership(a, team).unwrap();
    assert!(hit_names(v, "osprey").is_empty());

    v.update_person(a, &PersonInput::named("Augusta")).unwrap();
    assert!(hit_names(v, "ada").is_empty());
    assert_eq!(hit_names(v, "augusta"), ["Augusta"]);

    v.delete_person(a).unwrap();
    assert!(hit_names(v, "augusta").is_empty());
}

#[test]
fn name_matches_rank_above_note_matches() {
    let f = new_vault();
    let v = &f.vault;
    v.create_person(&PersonInput {
        name: "Zoe".into(),
        notes: "Works closely with Rust folks".into(),
        ..Default::default()
    })
    .unwrap();
    person(v, "Rusty Ryan");
    assert_eq!(hit_names(v, "rust"), ["Rusty Ryan", "Zoe"]);
}

#[test]
fn diacritics_and_hostile_input_are_handled() {
    let f = new_vault();
    let v = &f.vault;
    person(v, "José Müller");
    assert_eq!(hit_names(v, "jose muller"), ["José Müller"]);
    assert_eq!(hit_names(v, "JOSÉ"), ["José Müller"]);
    for q in ["\"", "*", "NEAR(", "a OR", "-", ")(", "' OR 1=1 --", ""] {
        v.search(q, 10).unwrap();
    }
    assert_eq!(v.search("  ", 10).unwrap(), SearchResults::default());
}

#[test]
fn snippet_highlights_the_match() {
    let f = new_vault();
    let v = &f.vault;
    v.create_person(&PersonInput {
        name: "Ada".into(),
        notes: "great at negotiating vendor contracts".into(),
        ..Default::default()
    })
    .unwrap();
    let hit = &v.search("vendor", 5).unwrap().people[0];
    assert!(
        hit.snippet
            .contains(&format!("{HIGHLIGHT_START}vendor{HIGHLIGHT_END}")),
        "{:?}",
        hit.snippet
    );
}

#[test]
fn also_returns_units_projects_and_topics() {
    let f = new_vault();
    let v = &f.vault;
    unit(v, "Data Platform", OrgKind::Team, None);
    project(v, "Data Lake");
    v.topic_by_name("Data modelling").unwrap();
    v.topic_by_name("Design").unwrap();
    let r = v.search("data", 10).unwrap();
    assert_eq!(r.org_units.len(), 1);
    assert_eq!(r.projects.len(), 1);
    assert_eq!(
        r.topics.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["Data modelling"]
    );
    // LIKE wildcards are literal.
    assert!(v.search("Data%", 10).unwrap().topics.is_empty());
}

#[test]
fn limit_is_respected() {
    let f = new_vault();
    for i in 0..10 {
        person(&f.vault, &format!("Sam {i}"));
    }
    assert_eq!(f.vault.search("sam", 3).unwrap().people.len(), 3);
}
