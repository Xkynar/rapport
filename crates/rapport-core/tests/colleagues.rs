//! Implicit teammate links: colleagues, intro paths through a shared team,
//! and recorded relationships overriding them.
mod common;
use common::*;
use rapport_core::*;
use serde_json::json;

#[test]
fn current_and_former_teammates_are_colleagues_but_a_company_is_not() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    let a = unit(v, "Team A", OrgKind::Team, Some(acme));
    let b = unit(v, "Team B", OrgKind::Team, Some(acme));
    let guy = person(v, "Guy");
    let ann = person(v, "Ann");
    let bea = person(v, "Bea");
    let late = person(v, "Late");
    let boss = person(v, "Boss");
    v.add_membership(guy, a, None).unwrap();
    v.set_membership_period(guy, a, Some("2022-01"), Some("2025-03"))
        .unwrap();
    v.add_membership(guy, b, None).unwrap();
    v.set_membership_period(guy, b, Some("2025-03"), None)
        .unwrap();
    v.add_membership(ann, a, None).unwrap();
    v.add_membership(bea, b, None).unwrap();
    // Joined Team A after Guy left: never worked together.
    v.add_membership(late, a, None).unwrap();
    v.set_membership_period(late, a, Some("2025-06"), None)
        .unwrap();
    v.add_membership(boss, acme, None).unwrap();
    v.add_membership(guy, acme, None).unwrap();

    let c = v.colleagues(guy).unwrap();
    let got: Vec<(&str, &str, bool, Option<&str>)> = c
        .iter()
        .map(|c| {
            (
                c.person.name.as_str(),
                c.unit.as_str(),
                c.current,
                c.until.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("Bea", "Team B", true, None),
            ("Ann", "Team A", false, Some("2025-03"))
        ]
    );
}

#[test]
fn intro_paths_go_through_teams_unless_a_relationship_says_otherwise() {
    let f = new_vault();
    let v = &f.vault;
    let team = unit(v, "Payments", OrgKind::Team, None);
    let old = unit(v, "Platform", OrgKind::Team, None);
    let me = person(v, "Me");
    let ana = person(v, "Ana");
    let rui = person(v, "Rui");
    let zed = person(v, "Zed");
    v.set_me(me).unwrap();
    v.add_membership(me, team, None).unwrap();
    v.add_membership(ana, team, None).unwrap();
    v.add_membership(ana, old, None).unwrap();
    v.set_membership_period(ana, old, None, Some("2025-01"))
        .unwrap();
    v.add_membership(rui, old, None).unwrap();
    v.add_membership(zed, team, None).unwrap();

    let path = v.intro_path(rui).unwrap().unwrap();
    assert_eq!(names(&path), vec!["Me", "Ana", "Rui"]);
    assert_eq!(
        v.describe_path(&path).unwrap(),
        vec![
            "Me → Ana: both in Payments",
            "Ana → Rui: worked together in Platform until Jan 2025"
        ]
    );

    let r = v.who_to_ask(Target::OrgUnit(old), 10).unwrap();
    let rui_c = r.iter().find(|c| c.person.id == rui).unwrap();
    assert!(
        rui_c.reasons.contains(&"Intro via Ana".to_string()),
        "{:?}",
        rui_c.reasons
    );
    assert!(
        rui_c
            .reasons
            .contains(&"Ana and Rui: worked together in Platform until Jan 2025".to_string()),
        "{:?}",
        rui_c.reasons
    );
    let r = v.who_to_ask(Target::OrgUnit(team), 10).unwrap();
    let zed_c = r.iter().find(|c| c.person.id == zed).unwrap();
    assert!(
        zed_c
            .reasons
            .contains(&"Your colleague in Payments".to_string()),
        "{:?}",
        zed_c.reasons
    );

    // A bad relationship between teammates blocks the shared-team link.
    rel(v, ana, rui, -1);
    assert!(v.intro_path(rui).unwrap().is_none());
    // A good one is used as is.
    rel(v, ana, rui, 1);
    let path = v.intro_path(rui).unwrap().unwrap();
    assert_eq!(
        v.describe_path(&path).unwrap()[1],
        "Ana → Rui: colleague (friendly)"
    );
}

#[test]
fn assistants_see_former_colleagues_and_how_a_path_is_linked() {
    let f = new_vault();
    let v = &f.vault;
    let t = unit(v, "Payments", OrgKind::Team, None);
    let me = person(v, "Me");
    let ana = person(v, "Ana");
    v.set_me(me).unwrap();
    v.add_membership(me, t, None).unwrap();
    v.add_membership(ana, t, None).unwrap();
    v.set_membership_period(ana, t, Some("2024-01"), Some("2025-06"))
        .unwrap();

    let out = v
        .assistant_call("get_people", &json!({ "names": ["Ana"] }))
        .unwrap();
    let doc: serde_json::Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(
        doc["people"][0]["former_colleagues"],
        json!(["Me (Payments, until Jun 2025)"])
    );
    let out = v
        .assistant_call("intro_path", &json!({ "to": "Ana" }))
        .unwrap();
    let p: serde_json::Value = serde_json::from_str(&out.text).unwrap();
    assert_eq!(
        p["steps"],
        json!(["Me → Ana: worked together in Payments until Jun 2025"])
    );
}
