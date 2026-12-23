//! Personal details, interests as tags, and upcoming dates.
mod common;

use common::*;
use rapport_core::*;

fn kd(label: &str, date: &str, yearly: bool) -> KeyDate {
    KeyDate {
        label: label.into(),
        date: date.into(),
        yearly,
    }
}

#[test]
fn personal_details_are_saved_validated_and_searchable() {
    let f = new_vault();
    let v = &f.vault;
    let ana = person(v, "Ana");
    let p = v
        .set_personal(
            ana,
            &Personal {
                family: vec![
                    FamilyMember {
                        name: "Rui".into(),
                        relation: "partner".into(),
                        ..Default::default()
                    },
                    FamilyMember {
                        name: " Mia ".into(),
                        relation: "daughter".into(),
                        birth_year: Some(2019),
                        birthday: Some("06-14".into()),
                        notes: "loves dinosaurs".into(),
                    },
                    FamilyMember {
                        name: "  ".into(),
                        ..Default::default()
                    },
                ],
                dates: vec![
                    kd("Birthday", "1988-03-02", true),
                    kd("Moving to Porto", "2027-02-01", false),
                ],
                interests: vec!["Cycling".into(), "cycling".into(), "Jazz".into()],
            },
        )
        .unwrap();
    assert_eq!(p.family.len(), 2);
    assert_eq!(p.family[1].name, "Mia");
    assert_eq!(p.interests, ["Cycling", "Jazz"]);
    assert_eq!(v.person_detail(ana).unwrap().personal, p);

    // Everything is searchable.
    for q in ["dinosaurs", "jazz", "porto", "Mia"] {
        assert_eq!(v.search(q, 5).unwrap().people.len(), 1, "{q}");
    }

    let bad = |p: Personal| v.set_personal(ana, &p).unwrap_err();
    assert!(matches!(
        bad(Personal {
            dates: vec![kd("X", "13-40", true)],
            ..Default::default()
        }),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(Personal {
            dates: vec![kd("Trip", "05-01", false)],
            ..Default::default()
        }),
        Error::Invalid(_)
    ));
    assert!(matches!(
        bad(Personal {
            family: vec![FamilyMember {
                name: "Z".into(),
                birth_year: Some(12),
                ..Default::default()
            }],
            ..Default::default()
        }),
        Error::Invalid(_)
    ));
    assert_eq!(v.personal(ana).unwrap(), p, "a bad save changes nothing");
}

#[test]
fn interests_are_shared_tags() {
    let f = new_vault();
    let v = &f.vault;
    let (a, b, c) = (person(v, "Ana"), person(v, "Bo"), person(v, "Cy"));
    let tags = |id, t: &[&str]| {
        v.set_personal(
            id,
            &Personal {
                interests: t.iter().map(|s| s.to_string()).collect(),
                ..Default::default()
            },
        )
        .unwrap()
    };
    tags(a, &["Cycling", "Chess"]);
    assert_eq!(
        tags(b, &["cycling"]).interests,
        ["Cycling"],
        "reuses the existing spelling"
    );
    tags(c, &["Ciclismo"]);

    assert_eq!(
        v.list_interests().unwrap(),
        [
            RoleCount {
                name: "Chess".into(),
                people: 1
            },
            RoleCount {
                name: "Ciclismo".into(),
                people: 1
            },
            RoleCount {
                name: "Cycling".into(),
                people: 2
            },
        ]
    );
    let names = |ps: Vec<PersonRef>| ps.into_iter().map(|p| p.name).collect::<Vec<_>>();
    assert_eq!(
        names(v.people_with_interest("CYCLING").unwrap()),
        ["Ana", "Bo"]
    );

    assert_eq!(v.rename_interest("ciclismo", "cycling").unwrap(), "Cycling");
    assert_eq!(
        names(v.people_with_interest("Cycling").unwrap()),
        ["Ana", "Bo", "Cy"]
    );
    assert!(matches!(
        v.rename_interest("Golf", "x"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn coming_up_lists_birthdays_family_and_key_dates() {
    let f = new_vault();
    let v = &f.vault;
    let ana = person(v, "Ana");
    let bo = person(v, "Bo");
    v.set_personal(
        ana,
        &Personal {
            family: vec![FamilyMember {
                name: "Mia".into(),
                relation: "daughter".into(),
                birth_year: Some(2019),
                birthday: Some("12-20".into()),
                ..Default::default()
            }],
            dates: vec![
                kd("Birthday", "1988-01-03", true),
                kd("Joined Acme", "2020-12-15", true),
                kd("Moving to Porto", "2027-02-01", false),
                kd("Leap day party", "02-29", true),
            ],
            ..Default::default()
        },
    )
    .unwrap();
    v.set_personal(
        bo,
        &Personal {
            dates: vec![kd("Birthday", "12-31", true)],
            ..Default::default()
        },
    )
    .unwrap();

    let cal = v.upcoming_dates("2026-12-12", "2027-03-01").unwrap();
    let rows: Vec<_> = cal
        .iter()
        .map(|e| {
            (
                e.date.as_str(),
                e.person.name.as_str(),
                e.title.as_str(),
                e.detail.as_deref(),
                e.kind.as_str(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("2026-12-15", "Ana", "Joined Acme", Some("6 years"), "date"),
            (
                "2026-12-20",
                "Ana",
                "Mia's birthday (daughter)",
                Some("turns 7"),
                "family"
            ),
            ("2026-12-31", "Bo", "Birthday", None, "birthday"),
            (
                "2027-01-03",
                "Ana",
                "Birthday",
                Some("turns 39"),
                "birthday"
            ),
            ("2027-02-01", "Ana", "Moving to Porto", None, "date"),
            ("2027-02-28", "Ana", "Leap day party", None, "date"),
        ]
    );
    assert!(v.upcoming_dates("2026-12-01", "nope").is_err());
}
