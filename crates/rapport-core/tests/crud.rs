mod common;

use common::*;
use rapport_core::*;

#[test]
fn person_create_update_delete() {
    let f = new_vault();
    let v = &f.vault;
    let p = v
        .create_person(&PersonInput {
            name: "  Grace Hopper ".into(),
            title: Some("Rear Admiral".into()),
            email: Some("   ".into()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(p.name, "Grace Hopper");
    assert_eq!(p.title.as_deref(), Some("Rear Admiral"));
    assert_eq!(p.email, None, "blank optional fields become None");
    assert!(!p.is_me);

    let u = v
        .update_person(
            p.id,
            &PersonInput {
                location: Some("Arlington".into()),
                ..PersonInput::named("Grace")
            },
        )
        .unwrap();
    assert_eq!(u.name, "Grace");
    assert_eq!(
        u.title.as_deref(),
        Some("Rear Admiral"),
        "no title in the input keeps it"
    );
    assert_eq!(u.location.as_deref(), Some("Arlington"));
    let cleared = v
        .update_person(
            p.id,
            &PersonInput {
                title: Some(" ".into()),
                ..PersonInput::named("Grace")
            },
        )
        .unwrap();
    assert_eq!(cleared.title, None, "an empty title clears it");

    // The headline is the role in their home unit, when they have one.
    let navy = v
        .create_org_unit(&OrgUnitInput {
            name: "Navy".into(),
            kind: OrgKind::Company,
            ..Default::default()
        })
        .unwrap();
    let team = unit(v, "Compilers", OrgKind::Team, Some(navy.id));
    v.add_membership(p.id, navy.id, Some("Officer".into()))
        .unwrap();
    v.add_membership(p.id, team, Some("Team lead".into()))
        .unwrap();
    assert_eq!(
        v.get_person(p.id).unwrap().title.as_deref(),
        Some("Team lead"),
        "the most specific unit wins"
    );
    assert_eq!(
        v.list_people().unwrap()[0].title.as_deref(),
        Some("Team lead")
    );
    v.end_membership(p.id, team, "2026-01").unwrap();
    assert_eq!(
        v.get_person(p.id).unwrap().title.as_deref(),
        Some("Officer"),
        "past memberships don't count"
    );

    v.delete_person(p.id).unwrap();
    assert!(matches!(v.get_person(p.id), Err(Error::NotFound(_))));
    assert!(matches!(v.delete_person(p.id), Err(Error::NotFound(_))));
    assert!(matches!(
        v.update_person(p.id, &PersonInput::named("x")),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn person_name_is_required() {
    let f = new_vault();
    assert!(matches!(
        f.vault.create_person(&PersonInput::named("   ")),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn people_are_listed_alphabetically_case_insensitive() {
    let f = new_vault();
    for n in ["bob", "Alice", "carol"] {
        person(&f.vault, n);
    }
    let names: Vec<_> = f
        .vault
        .list_people()
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, ["Alice", "bob", "carol"]);
}

#[test]
fn only_one_person_is_me() {
    let f = new_vault();
    let v = &f.vault;
    assert_eq!(v.me().unwrap(), None);
    let a = person(v, "A");
    let b = person(v, "B");
    v.set_me(a).unwrap();
    assert_eq!(v.me().unwrap().unwrap().id, a);
    v.set_me(b).unwrap();
    assert_eq!(v.me().unwrap().unwrap().id, b);
    assert!(!v.get_person(a).unwrap().is_me);
    assert!(v.set_me(999).is_err());
    assert_eq!(
        v.me().unwrap().unwrap().id,
        b,
        "failed set_me leaves me unchanged"
    );
}

#[test]
fn org_units_nest_and_reject_cycles() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    let eng = unit(v, "Engineering", OrgKind::Department, Some(acme));
    let core = unit(v, "Core", OrgKind::Team, Some(eng));
    assert_eq!(v.get_org_unit(core).unwrap().parent_id, Some(eng));

    let cycle = OrgUnitInput {
        name: "Acme".into(),
        kind: OrgKind::Company,
        parent_id: Some(core),
        notes: String::new(),
        ..Default::default()
    };
    assert!(matches!(
        v.update_org_unit(acme, &cycle),
        Err(Error::Invalid(_))
    ));
    let self_parent = OrgUnitInput {
        parent_id: Some(acme),
        ..cycle.clone()
    };
    assert!(matches!(
        v.update_org_unit(acme, &self_parent),
        Err(Error::Invalid(_))
    ));
    assert!(v
        .create_org_unit(&OrgUnitInput {
            parent_id: Some(999),
            ..cycle
        })
        .is_err());

    // Deleting a parent lifts children to the top level.
    v.delete_org_unit(eng).unwrap();
    assert_eq!(v.get_org_unit(core).unwrap().parent_id, None);
}

#[test]
fn org_units_can_be_edited_moved_and_unnested() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    let eng = unit(v, "Engineering", OrgKind::Department, Some(acme));
    let core = unit(v, "Core", OrgKind::Team, None);
    let ada = person(v, "Ada");
    v.add_membership(ada, core, Some("lead".into())).unwrap();

    // Rename, change kind and move under Engineering in one edit (as a drag
    // and drop in the org chart does).
    let edited = v
        .update_org_unit(
            core,
            &OrgUnitInput {
                name: "Core Platform".into(),
                kind: OrgKind::Department,
                parent_id: Some(eng),
                notes: "Owns the runtime".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(edited.name, "Core Platform");
    assert_eq!(edited.kind, OrgKind::Department);
    assert_eq!(edited.parent_id, Some(eng));
    assert_eq!(v.org_unit_members(core).unwrap().len(), 1);
    // Search follows the rename through the membership.
    let hits = v.search("platform", 50).unwrap();
    assert!(hits.people.iter().any(|h| h.person.id == ada));

    // Dragging to the top level un-nests it.
    let top = v
        .update_org_unit(
            core,
            &OrgUnitInput {
                name: edited.name.clone(),
                kind: edited.kind,
                parent_id: None,
                notes: edited.notes.clone(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(top.parent_id, None);
    // A parent can't be dropped into its own descendant.
    let acme_unit = v.get_org_unit(acme).unwrap();
    assert!(matches!(
        v.update_org_unit(
            acme,
            &OrgUnitInput {
                name: acme_unit.name,
                kind: acme_unit.kind,
                parent_id: Some(eng),
                notes: acme_unit.notes,
                ..Default::default()
            }
        ),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn memberships_and_roles() {
    let f = new_vault();
    let v = &f.vault;
    let ada = person(v, "Ada");
    let team = unit(v, "Platform", OrgKind::Team, None);
    v.add_membership(ada, team, Some("lead".into())).unwrap();
    v.add_membership(ada, team, Some("manager".into())).unwrap(); // upsert
    let m = v.person_memberships(ada).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].role.as_deref(), Some("manager"));
    assert_eq!(v.org_unit_members(team).unwrap()[0].person.name, "Ada");

    v.remove_membership(ada, team).unwrap();
    assert!(v.person_memberships(ada).unwrap().is_empty());
    assert!(v.add_membership(ada, 999, None).is_err());
}

#[test]
fn projects_and_members() {
    let f = new_vault();
    let v = &f.vault;
    let ada = person(v, "Ada");
    let pid = project(v, "Atlas");
    v.add_project_member(pid, ada, Some("PM".into())).unwrap();
    let roles = v.person_projects(ada).unwrap();
    assert!(!roles[0].project.ongoing);
    assert_eq!(roles[0].role.as_deref(), Some("PM"));

    let upd = v
        .update_project(
            pid,
            &ProjectInput {
                name: "Atlas 2".into(),
                description: "d".into(),
                ongoing: true,
                unit_ids: None,
            },
        )
        .unwrap();
    assert!(upd.ongoing);
    v.delete_project(pid).unwrap();
    assert!(v.person_projects(ada).unwrap().is_empty());
}

#[test]
fn topics_are_case_insensitive_and_levels_validated() {
    let f = new_vault();
    let v = &f.vault;
    let ada = person(v, "Ada");
    let t1 = v.topic_by_name("Rust").unwrap();
    let t2 = v.topic_by_name("  rust ").unwrap();
    assert_eq!(t1, t2);
    assert_eq!(v.list_topics().unwrap().len(), 1);

    v.set_person_topic(ada, t1.id, 2, "wrote the borrow checker talk")
        .unwrap();
    assert!(matches!(
        v.set_person_topic(ada, t1.id, 3, ""),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        v.set_person_topic(ada, t1.id, -3, ""),
        Err(Error::Invalid(_))
    ));
    let go = v.topic_by_name("Go").unwrap();
    v.set_person_topic(ada, go.id, -1, "").unwrap();

    let ts = v.person_topics(ada).unwrap();
    assert_eq!(
        ts.iter()
            .map(|t| (t.topic.name.as_str(), t.level))
            .collect::<Vec<_>>(),
        [("Rust", 2), ("Go", -1)]
    );

    v.delete_topic(go.id).unwrap();
    assert_eq!(v.person_topics(ada).unwrap().len(), 1);
}

#[test]
fn one_relationship_per_pair() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "A");
    let b = person(v, "B");
    let c = person(v, "C");
    rel(v, b, a, 2);
    // Saving the pair again, in either order, updates the same entry.
    let r = v
        .upsert_relationship(&RelationshipInput {
            a_id: a,
            b_id: b,
            kind: "mentor".into(),
            sentiment: -1,
            notes: "tense since the reorg".into(),
        })
        .unwrap();
    assert_eq!(v.list_relationships().unwrap().len(), 1);
    assert_eq!((r.kind.as_str(), r.sentiment), ("mentor", -1));
    rel(v, c, a, 1);

    // Seen from either side, the person asked about is `a`.
    let of_a = v.relationships_of(a).unwrap();
    assert_eq!(of_a.len(), 2);
    assert!(of_a.iter().all(|r| r.a.id == a));
    assert_eq!(
        of_a.iter().map(|r| r.b.name.as_str()).collect::<Vec<_>>(),
        ["B", "C"]
    );
    let of_b = v.relationships_of(b).unwrap();
    assert_eq!((of_b[0].a.id, of_b[0].other(b).id), (b, a));
    assert_eq!(v.relationship_between(b, a).unwrap().unwrap().id, r.id);
    assert_eq!(v.relationship_between(b, c).unwrap(), None);

    let bad = |from, to, kind: &str, sentiment| RelationshipInput {
        a_id: from,
        b_id: to,
        kind: kind.into(),
        sentiment,
        notes: String::new(),
    };
    assert!(matches!(
        v.upsert_relationship(&bad(a, a, "x", 0)),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        v.upsert_relationship(&bad(a, b, " ", 0)),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        v.upsert_relationship(&bad(a, b, "x", 5)),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        v.upsert_relationship(&bad(a, 999, "x", 0)),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn interactions_newest_first_and_dates_validated() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "A");
    let log = |date: &str| {
        v.add_interaction(&InteractionInput {
            person_id: a,
            date: date.into(),
            kind: "1:1".into(),
            summary: format!("on {date}"),
        })
    };
    log("2026-01-05").unwrap();
    log("2026-03-01").unwrap();
    let first = log("2025-12-31").unwrap();
    for bad in ["2026-13-01", "yesterday", "2026-1-1", "2026-02-00"] {
        assert!(matches!(log(bad), Err(Error::Invalid(_))), "{bad}");
    }
    let dates: Vec<_> = v
        .list_interactions(a)
        .unwrap()
        .into_iter()
        .map(|i| i.date)
        .collect();
    assert_eq!(dates, ["2026-03-01", "2026-01-05", "2025-12-31"]);

    v.delete_interaction(first.id).unwrap();
    assert!(matches!(
        v.delete_interaction(first.id),
        Err(Error::NotFound(_))
    ));
    assert_eq!(v.list_interactions(a).unwrap().len(), 2);
}

#[test]
fn deleting_a_person_cascades() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "A");
    let b = person(v, "B");
    let team = unit(v, "T", OrgKind::Team, None);
    v.add_membership(a, team, None).unwrap();
    rel(v, a, b, 1);
    rel(v, b, a, 1);
    v.add_interaction(&InteractionInput {
        person_id: a,
        date: "2026-01-01".into(),
        kind: String::new(),
        summary: String::new(),
    })
    .unwrap();

    v.delete_person(a).unwrap();
    assert!(v.org_unit_members(team).unwrap().is_empty());
    assert!(v.list_relationships().unwrap().is_empty());
    assert!(v.relationships_of(b).unwrap().is_empty());
}

#[test]
fn person_detail_gathers_everything() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "A");
    let b = person(v, "B");
    v.add_membership(a, unit(v, "T", OrgKind::Team, None), None)
        .unwrap();
    v.add_project_member(project(v, "P"), a, None).unwrap();
    let t = v.topic_by_name("SQL").unwrap();
    v.set_person_topic(a, t.id, 1, "").unwrap();
    rel(v, a, b, 1);
    rel(v, b, a, 2);
    v.add_interaction(&InteractionInput {
        person_id: a,
        date: "2026-01-01".into(),
        kind: String::new(),
        summary: "hi".into(),
    })
    .unwrap();

    let d = v.person_detail(a).unwrap();
    assert_eq!(
        (
            d.memberships.len(),
            d.projects.len(),
            d.topics.len(),
            d.relationships.len(),
            d.interactions.len()
        ),
        (1, 1, 1, 1, 1)
    );
    // It serialises for the UI.
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json["person"]["name"], "A");
}

#[test]
fn projects_link_to_many_units_and_units_to_many_projects() {
    let f = new_vault();
    let v = &f.vault;
    let a = unit(v, "A", OrgKind::Team, None);
    let b = unit(v, "B", OrgKind::Team, None);
    let x = project(v, "X");
    let y = v
        .create_project(&ProjectInput {
            name: "Y".into(),
            ongoing: true,
            unit_ids: Some(vec![a]),
            ..Default::default()
        })
        .unwrap();
    assert!(y.ongoing);
    assert_eq!(y.unit_ids, vec![a]);
    assert_eq!(
        v.set_project_units(x, &[b, a]).unwrap().unit_ids,
        vec![a, b]
    );
    assert_eq!(v.unit_projects(a).unwrap().len(), 2);
    // Updating without unit_ids keeps the links; deleting a unit drops them.
    let x2 = v
        .update_project(
            x,
            &ProjectInput {
                name: "X2".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(x2.unit_ids, vec![a, b]);
    v.delete_org_unit(b).unwrap();
    assert_eq!(v.get_project(x).unwrap().unit_ids, vec![a]);
    assert!(v.set_project_units(x, &[999]).is_err());
    assert_eq!(
        v.get_project(x).unwrap().unit_ids,
        vec![a],
        "a failed update changes nothing"
    );
}
