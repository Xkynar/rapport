mod common;

use common::*;
use rapport_core::*;

fn ranked(v: &Vault, t: Target) -> Vec<Candidate> {
    v.who_to_ask(t, 50).unwrap()
}

fn ranked_names(v: &Vault, t: Target) -> Vec<String> {
    ranked(v, t).into_iter().map(|c| c.person.name).collect()
}

// ---------- intro paths ----------

#[test]
fn intro_path_requires_me() {
    let f = new_vault();
    let a = person(&f.vault, "A");
    assert!(matches!(f.vault.intro_path(a), Err(Error::NoMe)));
}

#[test]
fn intro_path_direct_multi_hop_and_self() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let a = person(v, "Alice");
    let b = person(v, "Bob");
    let c = person(v, "Carol");
    rel(v, me, a, 1);
    rel(v, a, b, 2);
    rel(v, b, c, 0);

    assert_eq!(names(&v.intro_path(me).unwrap().unwrap()), ["Me"]);
    assert_eq!(names(&v.intro_path(a).unwrap().unwrap()), ["Me", "Alice"]);
    assert_eq!(
        names(&v.intro_path(c).unwrap().unwrap()),
        ["Me", "Alice", "Bob", "Carol"]
    );
}

#[test]
fn intro_path_is_shortest() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let [a, b, c, d] = ["A", "B", "C", "D"].map(|n| person(v, n));
    // Long way: me-a-b-c-d; short way: me-c-d.
    rel(v, me, a, 1);
    rel(v, a, b, 1);
    rel(v, b, c, 1);
    rel(v, c, d, 1);
    rel(v, me, c, 1);
    assert_eq!(names(&v.intro_path(d).unwrap().unwrap()), ["Me", "C", "D"]);
}

#[test]
fn intro_path_uses_relationships_recorded_in_either_direction() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let a = person(v, "A");
    rel(v, a, me, 1); // only A's view of me is recorded
    assert_eq!(names(&v.intro_path(a).unwrap().unwrap()), ["Me", "A"]);
}

#[test]
fn any_negative_sentiment_blocks_the_link() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let a = person(v, "A");
    let b = person(v, "B");
    rel(v, me, a, 2);
    rel(v, a, b, 1);
    assert!(v.intro_path(b).unwrap().is_some());

    // A and B don't get along: A is not a good person to introduce me to B.
    // (Saving the pair in the other order updates the same relationship.)
    rel(v, b, a, -1);
    assert_eq!(v.intro_path(b).unwrap(), None);
    rel(v, b, a, 0);
    assert!(v.intro_path(b).unwrap().is_some(), "acquainted is fine");
}

#[test]
fn intro_path_routes_around_hostility() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let [a, b, t] = ["A", "B", "Target"].map(|n| person(v, n));
    rel(v, me, a, 1);
    rel(v, a, t, -2);
    rel(v, me, b, 0);
    rel(v, b, t, 1);
    assert_eq!(
        names(&v.intro_path(t).unwrap().unwrap()),
        ["Me", "B", "Target"]
    );
}

#[test]
fn intro_path_between_arbitrary_people_and_unknown_ids() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "A");
    let b = person(v, "B");
    assert_eq!(v.intro_path_between(a, b).unwrap(), None);
    rel(v, a, b, 0);
    assert_eq!(
        names(&v.intro_path_between(b, a).unwrap().unwrap()),
        ["B", "A"]
    );
    assert!(matches!(
        v.intro_path_between(a, 999),
        Err(Error::NotFound(_))
    ));
}

// ---------- who to ask ----------

#[test]
fn topic_ranking_orders_by_level_and_skips_weak_people() {
    let f = new_vault();
    let v = &f.vault;
    let rust = v.topic_by_name("Rust").unwrap();
    let [exp, good, weak, neutral] = ["Expert", "Good", "Weak", "Neutral"].map(|n| person(v, n));
    v.set_person_topic(good, rust.id, 1, "").unwrap();
    v.set_person_topic(exp, rust.id, 2, "maintains our async runtime")
        .unwrap();
    v.set_person_topic(weak, rust.id, -2, "").unwrap();
    v.set_person_topic(neutral, rust.id, 0, "").unwrap();

    let r = ranked(v, Target::Topic(rust.id));
    assert_eq!(
        r.iter().map(|c| c.person.name.as_str()).collect::<Vec<_>>(),
        ["Expert", "Good"]
    );
    assert_eq!(
        r[0].reasons[0],
        "Expert at Rust: maintains our async runtime"
    );
    assert_eq!(r[1].reasons[0], "Good at Rust");
    assert!(r[0].score > r[1].score);
    assert!(r[0].intro_path.is_none(), "no 'me' means no path");
}

#[test]
fn me_is_never_a_candidate() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let t = v.topic_by_name("SQL").unwrap();
    v.set_person_topic(me, t.id, 2, "").unwrap();
    assert!(ranked(v, Target::Topic(t.id)).is_empty());
}

#[test]
fn relationships_break_ties_and_explain_themselves() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let t = v.topic_by_name("Kafka").unwrap();
    let [a, b, c, stranger] = ["Ann", "Ben", "Cid", "Stranger"].map(|n| person(v, n));
    for p in [a, b, c, stranger] {
        v.set_person_topic(p, t.id, 2, "").unwrap();
    }
    rel(v, me, b, 2); // close friend, direct
    rel(v, me, c, 1); // friendly, direct
    rel(v, me, a, -2); // I can't stand Ann

    rel(v, b, stranger, 1); // reachable via Ben

    let r = ranked(v, Target::Topic(t.id));
    assert_eq!(
        r.iter().map(|c| c.person.name.as_str()).collect::<Vec<_>>(),
        ["Ben", "Cid", "Stranger", "Ann"]
    );

    let ben = &r[0];
    assert!(ben.reasons.contains(&"You get along: close".to_string()));
    assert!(ben.reasons.contains(&"You know them directly".to_string()));

    let s = &r[2];
    assert!(
        s.reasons.contains(&"Intro via Ben".to_string()),
        "{:?}",
        s.reasons
    );
    assert_eq!(
        names(s.intro_path.as_ref().unwrap()),
        ["Me", "Ben", "Stranger"]
    );

    let ann = &r[3];
    assert!(ann.reasons.contains(&"You get along: hostile".to_string()));
    assert!(ann
        .reasons
        .contains(&"No friendly intro path yet".to_string()));
    assert!(ann.intro_path.is_none());
}

#[test]
fn project_ranking_lists_members_with_roles() {
    let f = new_vault();
    let v = &f.vault;
    let pid = project(v, "Atlas");
    let a = person(v, "Ann");
    let b = person(v, "Ben");
    person(v, "Outsider");
    v.add_project_member(pid, a, Some("PM".into())).unwrap();
    v.add_project_member(pid, b, None).unwrap();

    let r = ranked(v, Target::Project(pid));
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].reasons[0], "Works on project Atlas (PM)");
    assert_eq!(r[1].reasons[0], "Works on project Atlas");
}

#[test]
fn org_unit_ranking_includes_sub_units_but_prefers_direct_members() {
    let f = new_vault();
    let v = &f.vault;
    let eng = unit(v, "Engineering", OrgKind::Department, None);
    let core = unit(v, "Core", OrgKind::Team, Some(eng));
    let infra = unit(v, "Infra", OrgKind::Team, Some(core));
    let other = unit(v, "Sales", OrgKind::Department, None);
    let [head, dev, sre, seller] = ["Head", "Dev", "Sre", "Seller"].map(|n| person(v, n));
    v.add_membership(head, eng, Some("VP".into())).unwrap();
    v.add_membership(dev, core, None).unwrap();
    v.add_membership(sre, infra, None).unwrap();
    v.add_membership(seller, other, None).unwrap();
    // Someone in both the department and a sub-team is counted once, as direct.
    v.add_membership(dev, eng, None).unwrap();

    let r = ranked(v, Target::OrgUnit(eng));
    assert_eq!(
        r.iter().map(|c| c.person.name.as_str()).collect::<Vec<_>>(),
        ["Dev", "Head", "Sre"]
    );
    assert_eq!(r[0].reasons, ["Member of department Engineering"]);
    assert_eq!(r[1].reasons, ["Member of department Engineering (VP)"]);
    assert_eq!(r[2].reasons, ["In team Infra, part of Engineering"]);

    assert_eq!(ranked_names(v, Target::OrgUnit(infra)), ["Sre"]);
}

#[test]
fn unknown_targets_are_errors_and_limit_applies() {
    let f = new_vault();
    let v = &f.vault;
    assert!(matches!(
        v.who_to_ask(Target::Topic(42), 5),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        v.who_to_ask(Target::Project(42), 5),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        v.who_to_ask(Target::OrgUnit(42), 5),
        Err(Error::NotFound(_))
    ));

    let t = v.topic_by_name("x").unwrap();
    for i in 0..5 {
        let p = person(v, &format!("P{i}"));
        v.set_person_topic(p, t.id, 1, "").unwrap();
    }
    assert_eq!(v.who_to_ask(Target::Topic(t.id), 2).unwrap().len(), 2);
}

#[test]
fn target_json_shape_matches_the_ui() {
    let t: Target = serde_json::from_str(r#"{"type":"org_unit","id":7}"#).unwrap();
    assert_eq!(t, Target::OrgUnit(7));
    assert_eq!(
        serde_json::to_string(&Target::Topic(1)).unwrap(),
        r#"{"type":"topic","id":1}"#
    );
}

#[test]
fn project_ranking_uses_linked_teams_and_their_sub_units() {
    let f = new_vault();
    let v = &f.vault;
    let dept = unit(v, "Payments", OrgKind::Department, None);
    let checkout = unit(v, "Checkout", OrgKind::Team, Some(dept));
    let squad = unit(v, "Checkout API", OrgKind::Team, Some(checkout));
    let other = unit(v, "Search", OrgKind::Team, Some(dept));
    let x = project(v, "X");
    let bernard = person(v, "Bernard");
    let dev = person(v, "Dev");
    let api = person(v, "Api");
    let searcher = person(v, "Searcher");
    v.add_project_member(x, bernard, Some("PO".into())).unwrap();
    v.add_membership(dev, checkout, None).unwrap();
    v.add_membership(api, squad, None).unwrap();
    v.add_membership(searcher, other, None).unwrap();
    v.set_project_units(x, &[checkout]).unwrap();

    let r = ranked(v, Target::Project(x));
    let names: Vec<&str> = r.iter().map(|c| c.person.name.as_str()).collect();
    assert_eq!(names[0], "Bernard", "the PO comes first");
    assert!(names.contains(&"Dev") && names.contains(&"Api"));
    assert!(!names.contains(&"Searcher"));
    let dev_r = r.iter().find(|c| c.person.name == "Dev").unwrap();
    assert_eq!(dev_r.reasons[0], "In Checkout, which works on X");
    assert_eq!(v.unit_projects(checkout).unwrap()[0].name, "X");
}

/// "Acquainted" (0) means you know each other: it's a direct link, but it
/// isn't a reason worth listing.
#[test]
fn acquainted_is_a_link_without_a_feeling() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let t = v.topic_by_name("Kafka").unwrap();
    let a = person(v, "Ann");
    v.set_person_topic(a, t.id, 2, "").unwrap();
    rel(v, me, a, 0);
    let r = ranked(v, Target::Topic(t.id));
    assert!(
        r[0].reasons.contains(&"You know them directly".to_string()),
        "{:?}",
        r[0].reasons
    );
    assert!(
        !r[0].reasons.iter().any(|x| x.starts_with("You get along")),
        "{:?}",
        r[0].reasons
    );
}
