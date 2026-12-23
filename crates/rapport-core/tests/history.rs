//! Membership history: people move between teams and projects but keep what
//! they know and who they know.

mod common;

use common::*;
use rapport_core::*;

fn reasons_of(c: &[Candidate], name: &str) -> Vec<String> {
    c.iter()
        .find(|c| c.person.name == name)
        .map(|c| c.reasons.clone())
        .unwrap_or_default()
}

#[test]
fn moving_teams_keeps_the_old_membership_as_history() {
    let f = new_vault();
    let v = &f.vault;
    let ana = person(v, "Ana");
    let a = unit(v, "Payments", OrgKind::Team, None);
    let b = unit(v, "Platform", OrgKind::Team, None);
    v.add_membership(ana, a, Some("engineer".into())).unwrap();
    v.set_membership_period(ana, a, Some("2023-01"), None)
        .unwrap();

    v.move_membership(ana, a, b, "2026-03", Some("lead".into()))
        .unwrap();

    let ms = v.person_memberships(ana).unwrap();
    assert_eq!(ms.len(), 2);
    assert_eq!(
        ms[0].org_unit.name, "Platform",
        "current memberships come first"
    );
    assert_eq!(
        (ms[0].since.as_deref(), ms[0].until.as_deref()),
        (Some("2026-03"), None)
    );
    assert_eq!(ms[0].role.as_deref(), Some("lead"));
    assert_eq!(ms[1].org_unit.name, "Payments");
    assert_eq!(
        (ms[1].since.as_deref(), ms[1].until.as_deref()),
        (Some("2023-01"), Some("2026-03"))
    );
    assert_eq!(
        ms[1].role.as_deref(),
        Some("engineer"),
        "the old role is kept"
    );

    let old = v.org_unit_members(a).unwrap();
    assert_eq!(old[0].until.as_deref(), Some("2026-03"));

    // Re-joining makes them current again.
    v.add_membership(ana, a, None).unwrap();
    let back = v.person_memberships(ana).unwrap();
    assert!(back.iter().all(|m| m.until.is_none()));
}

#[test]
fn period_validation() {
    let f = new_vault();
    let v = &f.vault;
    let ana = person(v, "Ana");
    let a = unit(v, "Payments", OrgKind::Team, None);
    let p = project(v, "Checkout");
    v.add_membership(ana, a, None).unwrap();
    v.add_project_member(p, ana, None).unwrap();
    let bad = |r: Result<()>| matches!(r, Err(Error::Invalid(_)));
    assert!(bad(v.set_membership_period(ana, a, Some("March"), None)));
    assert!(bad(v.set_membership_period(ana, a, Some("2026-13"), None)));
    assert!(
        bad(v.set_membership_period(ana, a, Some("2026-05"), Some("2026-02"))),
        "left before joined"
    );
    assert!(bad(v.end_project_membership(p, ana, "2026/03/01")));
    // Same month in different precision is fine; blanks clear the date.
    v.set_membership_period(ana, a, Some("2026-03-15"), Some("2026-03"))
        .unwrap();
    v.set_membership_period(ana, a, Some("  "), None).unwrap();
    assert_eq!(v.person_memberships(ana).unwrap()[0].since, None);
    // Unknown memberships.
    let other = unit(v, "Data", OrgKind::Team, None);
    assert!(matches!(
        v.end_membership(ana, other, "2026-01"),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        v.move_membership(ana, a, a, "2026-01", None),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        v.move_membership(ana, a, 999, "2026-01", None),
        Err(Error::NotFound(_))
    ));
    assert!(
        v.person_memberships(ana).unwrap()[0].until.is_none(),
        "a failed move changes nothing"
    );
}

#[test]
fn past_project_members_rank_below_current_ones() {
    let f = new_vault();
    let v = &f.vault;
    let cur = person(v, "Current");
    let old = person(v, "Former");
    let p = project(v, "Checkout");
    v.add_project_member(p, cur, None).unwrap();
    v.add_project_member(p, old, None).unwrap();
    v.end_project_membership(p, old, "2026-03-31").unwrap();

    let c = v.who_to_ask(Target::Project(p), 10).unwrap();
    assert_eq!(
        c.iter().map(|c| c.person.name.as_str()).collect::<Vec<_>>(),
        ["Current", "Former"]
    );
    assert!(c[1].score > 0);
    assert!(c[0].score > c[1].score);
    assert_eq!(
        reasons_of(&c, "Former")[0],
        "Worked on project Checkout until Mar 2026"
    );

    let roles = v.person_projects(old).unwrap();
    assert_eq!(roles[0].until.as_deref(), Some("2026-03-31"));
}

#[test]
fn former_team_members_know_the_teams_projects() {
    let f = new_vault();
    let v = &f.vault;
    let lead = person(v, "Lead"); // on the project
    let mate = person(v, "Mate"); // in the team, not on the project
    let mover = person(v, "Mover"); // was in the team, moved on
    let stranger = person(v, "Stranger");
    let payments = unit(v, "Payments", OrgKind::Team, None);
    let platform = unit(v, "Platform", OrgKind::Team, None);
    for p in [lead, mate, mover] {
        v.add_membership(p, payments, None).unwrap();
    }
    v.add_membership(stranger, platform, None).unwrap();
    v.move_membership(mover, payments, platform, "2026-03", None)
        .unwrap();
    let checkout = project(v, "Checkout");
    v.add_project_member(checkout, lead, None).unwrap();

    let c = v.who_to_ask(Target::Project(checkout), 10).unwrap();
    let names: Vec<_> = c.iter().map(|c| c.person.name.as_str()).collect();
    assert_eq!(names, ["Lead", "Mate", "Mover"], "{c:#?}");
    assert_eq!(
        reasons_of(&c, "Mate"),
        ["In Payments, which works on Checkout"]
    );
    assert_eq!(
        reasons_of(&c, "Mover"),
        ["Was in Payments until Mar 2026, which works on Checkout"]
    );
    assert!(c[1].score > c[2].score);
}

#[test]
fn past_team_members_rank_below_current_ones_for_the_team() {
    let f = new_vault();
    let v = &f.vault;
    let org = unit(v, "Engineering", OrgKind::Department, None);
    let team = unit(v, "Payments", OrgKind::Team, Some(org));
    let other = unit(v, "Platform", OrgKind::Team, Some(org));
    let cur = person(v, "Current");
    let old = person(v, "Former");
    v.add_membership(cur, team, None).unwrap();
    v.add_membership(old, team, None).unwrap();
    v.move_membership(old, team, other, "2025-11", None)
        .unwrap();

    let c = v.who_to_ask(Target::OrgUnit(team), 10).unwrap();
    assert_eq!(
        c.iter().map(|c| c.person.name.as_str()).collect::<Vec<_>>(),
        ["Current", "Former"]
    );
    assert_eq!(
        reasons_of(&c, "Former"),
        ["Was in team Payments until Nov 2025"]
    );

    // For the department, Former is a current member of a sub-team: current wins over past.
    let d = v.who_to_ask(Target::OrgUnit(org), 10).unwrap();
    assert_eq!(
        reasons_of(&d, "Former"),
        ["In team Platform, part of Engineering"]
    );
}

#[test]
fn landscape_marks_past_memberships() {
    let f = new_vault();
    let v = &f.vault;
    let ana = person(v, "Ana");
    let a = unit(v, "Payments", OrgKind::Team, None);
    let b = unit(v, "Platform", OrgKind::Team, None);
    let p = project(v, "Checkout");
    v.add_membership(ana, a, None).unwrap();
    v.add_project_member(p, ana, None).unwrap();
    v.move_membership(ana, a, b, "2026-03", None).unwrap();
    v.end_project_membership(p, ana, "2026-03").unwrap();

    let l = v.landscape().unwrap();
    let edge = |id: String| l.edges.iter().find(|e| e.id == id).unwrap().clone();
    let old = edge(format!("member-p{ana}-o{a}"));
    assert!(old.past);
    assert_eq!(old.until.as_deref(), Some("2026-03"));
    assert!(!l
        .edges
        .iter()
        .any(|e| e.id == format!("member-p{ana}-o{b}")));
    let node = l.nodes.iter().find(|n| n.id == format!("p{ana}")).unwrap();
    assert_eq!(
        node.parent,
        Some(format!("o{b}")),
        "now sits in the new team's box"
    );
    assert!(edge(format!("project-p{ana}-j{p}")).past);
}

#[test]
fn month_year_formatting() {
    assert_eq!(month_year("2026-03"), "Mar 2026");
    assert_eq!(month_year("2025-12-31"), "Dec 2025");
    assert_eq!(month_year("whenever"), "whenever");
}
