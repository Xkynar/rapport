//! Roles: one shared list, matched ignoring case and accents, renamed and
//! merged everywhere, and filtered by unit.
mod common;

use common::*;
use rapport_core::*;

#[test]
fn roles_reuse_existing_spellings() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    let pay = unit(v, "Payments", OrgKind::Team, Some(acme));
    let (a, b, c) = (person(v, "Ana"), person(v, "Bo"), person(v, "Cy"));
    v.add_membership(a, pay, Some("Developer".into())).unwrap();
    v.add_membership(b, pay, Some("  developer ".into()))
        .unwrap();
    v.add_membership(c, pay, Some("Scrum   master".into()))
        .unwrap();
    let ck = project(v, "Checkout");
    v.add_project_member(ck, c, Some("DEVELOPER".into()))
        .unwrap();

    assert_eq!(
        v.person_memberships(b).unwrap()[0].role.as_deref(),
        Some("Developer")
    );
    assert_eq!(
        v.person_memberships(c).unwrap()[0].role.as_deref(),
        Some("Scrum master")
    );
    assert_eq!(
        v.person_projects(c).unwrap()[0].role.as_deref(),
        Some("Developer")
    );
    assert_eq!(
        v.list_roles().unwrap(),
        [
            RoleCount {
                name: "Developer".into(),
                people: 3
            },
            RoleCount {
                name: "Scrum master".into(),
                people: 1
            },
        ]
    );
    // Accents and case don't matter either way.
    let d = person(v, "Dee");
    v.add_membership(d, pay, Some("Desenvolvedor".into()))
        .unwrap();
    v.add_membership(a, acme, Some("désenvolvedor".into()))
        .unwrap();
    assert_eq!(
        v.person_memberships(a)
            .unwrap()
            .iter()
            .find(|m| m.org_unit.id == acme)
            .unwrap()
            .role
            .as_deref(),
        Some("Desenvolvedor")
    );
}

#[test]
fn rename_and_merge_roles() {
    let f = new_vault();
    let v = &f.vault;
    let t = unit(v, "Team", OrgKind::Team, None);
    let (a, b) = (person(v, "Ana"), person(v, "Bo"));
    v.add_membership(a, t, Some("Dev".into())).unwrap();
    v.add_membership(b, t, Some("Developer".into())).unwrap();

    assert_eq!(
        v.rename_role("dev", "Software engineer").unwrap(),
        "Software engineer"
    );
    assert_eq!(
        v.person_memberships(a).unwrap()[0].role.as_deref(),
        Some("Software engineer")
    );
    // Search follows the rename.
    assert_eq!(v.search("software", 5).unwrap().people.len(), 1);

    // Renaming onto an existing role merges them, keeping its spelling.
    assert_eq!(
        v.rename_role("Software engineer", "developer").unwrap(),
        "Developer"
    );
    assert_eq!(
        v.list_roles().unwrap(),
        [RoleCount {
            name: "Developer".into(),
            people: 2
        }]
    );

    let hits = v.search("devel", 5).unwrap();
    assert_eq!(
        hits.roles,
        [RoleCount {
            name: "Developer".into(),
            people: 2
        }]
    );
    assert!(matches!(
        v.rename_role("Nope", "X"),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        v.rename_role("Developer", "  "),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn people_with_a_role_in_a_unit_and_its_sub_units() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    let eng = unit(v, "Engineering", OrgKind::Department, Some(acme));
    let pay = unit(v, "Payments", OrgKind::Team, Some(eng));
    let data = unit(v, "Data", OrgKind::Department, Some(acme));
    let (a, b, c, d) = (
        person(v, "Ana"),
        person(v, "Bo"),
        person(v, "Cy"),
        person(v, "Dee"),
    );
    v.add_membership(a, pay, Some("Scrum master".into()))
        .unwrap();
    v.add_membership(b, data, Some("scrum master".into()))
        .unwrap();
    v.add_membership(c, eng, Some("Head".into())).unwrap();
    v.add_membership(d, pay, Some("Scrum master".into()))
        .unwrap();
    v.end_membership(d, pay, "2025-01").unwrap();

    let names = |hs: Vec<RoleHolder>| {
        hs.into_iter()
            .map(|h| (h.person.name, h.unit.name))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(v.people_with_role("SCRUM MASTER", None).unwrap()),
        [
            ("Ana".into(), "Payments".into()),
            ("Bo".into(), "Data".into())
        ]
    );
    assert_eq!(
        names(v.people_with_role("scrum master", Some(eng)).unwrap()),
        [("Ana".to_string(), "Payments".to_string())]
    );
    assert!(
        v.people_with_role("Scrum master", Some(pay))
            .unwrap()
            .iter()
            .all(|h| h.person.name != "Dee"),
        "past members are left out"
    );
    assert_eq!(
        names(v.people_with_role("Head", Some(acme)).unwrap()),
        [("Cy".to_string(), "Engineering".to_string())]
    );
}
