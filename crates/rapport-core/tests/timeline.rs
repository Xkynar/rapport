//! A person's timeline: moves between units and projects, and role changes.
mod common;

use common::*;
use rapport_core::*;

#[test]
fn timeline_shows_moves_and_role_changes() {
    let f = new_vault();
    let v = &f.vault;
    let acme = unit(v, "Acme", OrgKind::Company, None);
    let pay = unit(v, "Payments", OrgKind::Team, Some(acme));
    let data = unit(v, "Data", OrgKind::Team, Some(acme));
    let ana = person(v, "Ana");

    v.add_membership(ana, pay, Some("Developer".into()))
        .unwrap();
    v.set_membership_period(ana, pay, Some("2021-03"), None)
        .unwrap();
    v.add_membership(ana, pay, Some("Tech lead".into()))
        .unwrap();
    v.add_membership(ana, pay, Some("Tech lead".into()))
        .unwrap(); // same role: nothing new
    v.move_membership(ana, pay, data, "2026-01-15", Some("Head of Data".into()))
        .unwrap();
    let ck = project(v, "Checkout");
    v.add_project_member(ck, ana, None).unwrap();

    let t = v.person_timeline(ana).unwrap();
    let summary: Vec<_> = t
        .iter()
        .map(|e| {
            (
                e.kind,
                e.place.as_str(),
                e.role.as_deref(),
                e.previous.as_deref(),
                e.date.is_some(),
            )
        })
        .collect();
    let today_change = t
        .iter()
        .find(|e| e.kind == TimelineKind::RoleChanged)
        .unwrap();
    assert!(today_change.change_id.is_some());
    assert_eq!(
        summary,
        [
            // The role change is dated today, so it's the newest.
            (
                TimelineKind::RoleChanged,
                "Payments",
                Some("Tech lead"),
                Some("Developer"),
                true
            ),
            (
                TimelineKind::Joined,
                "Data",
                Some("Head of Data"),
                None,
                true
            ),
            (
                TimelineKind::Left,
                "Payments",
                Some("Tech lead"),
                None,
                true
            ),
            (
                TimelineKind::Joined,
                "Payments",
                Some("Developer"),
                None,
                true
            ),
            // Undated entries come last.
            (TimelineKind::Joined, "Checkout", None, None, false),
        ]
    );

    v.delete_role_change(today_change.change_id.unwrap())
        .unwrap();
    assert!(v
        .person_timeline(ana)
        .unwrap()
        .iter()
        .all(|e| e.kind != TimelineKind::RoleChanged));

    // Renaming a role renames it in the history too.
    v.add_project_member(ck, ana, Some("Reviewer".into()))
        .unwrap();
    v.rename_role("Reviewer", "Code reviewer").unwrap();
    let t = v.person_timeline(ana).unwrap();
    let change = t
        .iter()
        .find(|e| e.kind == TimelineKind::RoleChanged)
        .unwrap();
    assert_eq!(
        (change.place.as_str(), change.role.as_deref()),
        ("Checkout", Some("Code reviewer"))
    );
}
