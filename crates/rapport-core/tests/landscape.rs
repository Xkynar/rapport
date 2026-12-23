mod common;

use common::*;
use rapport_core::*;

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 16, b'J', b'F', b'I', b'F'];
const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
const WEBP: &[u8] = b"RIFF\x10\0\0\0WEBPVP8 ";

// ---------- photos ----------

#[test]
fn photo_roundtrip_and_has_photo_flag() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "Ada");
    assert!(!v.get_person(a).unwrap().has_photo);
    assert_eq!(v.person_photo(a).unwrap(), None);

    v.set_person_photo(a, JPEG, PNG).unwrap();
    assert!(v.get_person(a).unwrap().has_photo);
    assert!(v.list_people().unwrap()[0].has_photo);
    let photo = v.person_photo(a).unwrap().unwrap();
    assert_eq!(photo.format, ImageFormat::Jpeg);
    assert_eq!(photo.bytes, JPEG);
    assert!(photo.data_url().starts_with("data:image/jpeg;base64,/9j/"));
    assert_eq!(v.person_thumb(a).unwrap().unwrap().format, ImageFormat::Png);

    // Replacing keeps one row.
    v.set_person_photo(a, WEBP, JPEG).unwrap();
    assert_eq!(
        v.person_photo(a).unwrap().unwrap().format,
        ImageFormat::Webp
    );
    assert_eq!(v.person_thumbs().unwrap().len(), 1);

    v.remove_person_photo(a).unwrap();
    assert!(!v.get_person(a).unwrap().has_photo);
    assert!(v.person_thumbs().unwrap().is_empty());
}

#[test]
fn photo_validation() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "Ada");
    let bad = |photo: &[u8], thumb: &[u8]| {
        matches!(v.set_person_photo(a, photo, thumb), Err(Error::Invalid(_)))
    };
    assert!(bad(b"", JPEG));
    assert!(bad(b"GIF89a....", JPEG), "only jpeg/png/webp");
    assert!(bad(JPEG, b"<svg/>"), "svg is never accepted");
    let mut huge = JPEG.to_vec();
    huge.resize(photos::MAX_PHOTO_BYTES + 1, 0);
    assert!(bad(&huge, JPEG));
    let mut big_thumb = JPEG.to_vec();
    big_thumb.resize(photos::MAX_THUMB_BYTES + 1, 0);
    assert!(bad(JPEG, &big_thumb));
    assert!(matches!(
        v.set_person_photo(999, JPEG, JPEG),
        Err(Error::NotFound(_))
    ));
    assert!(!v.get_person(a).unwrap().has_photo);
}

#[test]
fn photos_are_deleted_with_the_person_and_stay_encrypted() {
    let f = new_vault();
    let v = &f.vault;
    let a = person(v, "Ada");
    let b = person(v, "Bob");
    let marker: Vec<u8> = [JPEG, b"UNIQUE-PHOTO-MARKER-1234567890"].concat();
    v.set_person_photo(a, &marker, JPEG).unwrap();
    v.set_person_photo(b, JPEG, JPEG).unwrap();
    v.delete_person(a).unwrap();
    let thumbs = v.person_thumbs().unwrap();
    assert_eq!(thumbs.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [b]);

    v.set_person_photo(b, &marker, JPEG).unwrap();
    let path = f.path();
    let Fixture { dir, vault } = f;
    vault.close().unwrap();
    let raw = std::fs::read(&path).unwrap();
    assert!(
        !raw.windows(20).any(|w| w == &marker[10..30]),
        "photo bytes must not appear in plaintext on disk"
    );
    drop(dir);
}

#[test]
fn image_format_sniffing() {
    assert_eq!(ImageFormat::sniff(JPEG), Some(ImageFormat::Jpeg));
    assert_eq!(ImageFormat::sniff(PNG), Some(ImageFormat::Png));
    assert_eq!(ImageFormat::sniff(WEBP), Some(ImageFormat::Webp));
    assert_eq!(ImageFormat::sniff(b"RIFF\0\0\0\0WAVE"), None);
    assert_eq!(ImageFormat::sniff(&[0xFF, 0xD8]), None);
}

// ---------- landscape ----------

#[test]
fn landscape_contains_every_kind_of_node_and_edge() {
    let f = new_vault();
    let v = &f.vault;
    let me = person(v, "Me");
    v.set_me(me).unwrap();
    let ana = v
        .create_person(&PersonInput {
            title: Some("Staff engineer".into()),
            ..PersonInput::named("Ana")
        })
        .unwrap()
        .id;
    v.set_person_photo(ana, JPEG, JPEG).unwrap();
    let co = unit(v, "Acme", OrgKind::Company, None);
    let team = unit(v, "Payments", OrgKind::Team, Some(co));
    v.add_membership(ana, team, Some("lead".into())).unwrap();
    let prod = project(v, "Checkout");
    v.add_project_member(prod, ana, None).unwrap();
    let rust = v.topic_by_name("Rust").unwrap();
    v.set_person_topic(ana, rust.id, 2, "wrote the core")
        .unwrap();
    rel(v, me, ana, 1);
    rel(v, ana, me, -1);

    let l = v.landscape().unwrap();
    let node = |id: &str| l.nodes.iter().find(|n| n.id == id).unwrap();
    assert_eq!(l.nodes.len(), 5, "topics are not on the map");
    assert!(node(&format!("p{me}")).is_me);
    let a = node(&format!("p{ana}"));
    assert_eq!(a.kind, "person");
    assert_eq!(
        a.subtitle.as_deref(),
        Some("lead"),
        "headline: the role in her team"
    );
    assert!(a.has_photo);
    assert_eq!(a.degree, 2, "project and one relationship");
    assert_eq!(
        a.parent,
        Some(format!("o{team}")),
        "people sit in their team's box"
    );
    assert_eq!(node(&format!("o{co}")).kind, "company");
    assert_eq!(node(&format!("o{co}")).parent, None);
    assert_eq!(node(&format!("o{team}")).kind, "team");
    assert_eq!(node(&format!("o{team}")).parent, Some(format!("o{co}")));
    assert_eq!(node(&format!("p{me}")).parent, None);
    assert_eq!(node(&format!("j{prod}")).kind, "project");
    assert!(l.nodes.iter().all(|n| n.kind != "topic"));

    let kinds: Vec<&str> = l.edges.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["project", "relationship"],
        "org structure is drawn as nested boxes, not lines; skills aren't drawn"
    );
    let pair = &l.edges[1];
    assert_eq!(
        (pair.source.as_str(), pair.target.as_str(), pair.value),
        (&*format!("p{me}"), &*format!("p{ana}"), -1),
        "one relationship per pair; the last save wins"
    );

    // Every edge points at existing nodes and ids are unique.
    let ids: std::collections::HashSet<_> = l.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids.len(), l.nodes.len());
    for e in &l.edges {
        assert!(ids.contains(e.source.as_str()) && ids.contains(e.target.as_str()));
    }
    let eids: std::collections::HashSet<_> = l.edges.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(eids.len(), l.edges.len());
}

#[test]
fn landscape_of_empty_vault_and_after_delete() {
    let f = new_vault();
    let v = &f.vault;
    assert_eq!(v.landscape().unwrap(), Landscape::default());
    let a = person(v, "A");
    let b = person(v, "B");
    rel(v, a, b, 2);
    v.delete_person(b).unwrap();
    let l = v.landscape().unwrap();
    assert_eq!(l.nodes.len(), 1);
    assert!(l.edges.is_empty());
    assert_eq!(l.nodes[0].degree, 0);
}

#[test]
fn landscape_serializes_for_the_ui() {
    let f = new_vault();
    person(&f.vault, "A");
    let json = serde_json::to_value(f.vault.landscape().unwrap()).unwrap();
    let n = &json["nodes"][0];
    for key in [
        "id",
        "kind",
        "ref_id",
        "label",
        "subtitle",
        "is_me",
        "has_photo",
        "degree",
        "parent",
        "ghost",
        "tag",
        "color",
    ] {
        assert!(n.get(key).is_some(), "missing {key}");
    }
}

#[test]
fn externals_sit_at_home_and_appear_as_ghosts_at_the_client() {
    let f = new_vault();
    let v = &f.vault;
    let nwc = v
        .create_org_unit(&OrgUnitInput {
            name: "Northwind Consulting".into(),
            kind: OrgKind::Company,
            alias: "NWC".into(),
            color: "#FF9900".into(),
            ..Default::default()
        })
        .unwrap();
    let pro = unit(v, "Cloud practice", OrgKind::Team, Some(nwc.id));
    let x = unit(v, "X Corp", OrgKind::Company, None);
    let x_eng = unit(v, "Engineering", OrgKind::Department, Some(x));
    let x_pay = unit(v, "Payments", OrgKind::Team, Some(x_eng));
    let ana = person(v, "Ana");
    v.add_membership(ana, nwc.id, None).unwrap(); // implied by Cloud practice
    v.add_membership(ana, pro, Some("architect".into()))
        .unwrap();
    v.add_membership_as(
        ana,
        x_pay,
        Some("tech lead".into()),
        Some(MembershipKind::External),
    )
    .unwrap();

    let l = v.landscape().unwrap();
    let node = |id: &str| l.nodes.iter().find(|n| n.id == id).unwrap();
    assert_eq!(node(&format!("p{ana}")).parent, Some(format!("o{pro}")));
    let ghost = node(&format!("g{ana}-{x_pay}"));
    assert!(ghost.ghost);
    assert_eq!(ghost.ref_id, ana);
    assert_eq!(ghost.parent, Some(format!("o{x_pay}")));
    assert_eq!(ghost.tag.as_deref(), Some("external"));
    assert_eq!(ghost.subtitle.as_deref(), Some("tech lead"));
    assert_eq!(
        l.nodes.iter().filter(|n| n.ghost).count(),
        1,
        "no ghost in NWC: she's already inside it via Cloud practice"
    );
    let link = l.edges.iter().find(|e| e.kind == "ghost").unwrap();
    assert_eq!(
        (link.source.as_str(), link.target.as_str()),
        (ghost.id.as_str(), &*format!("p{ana}"))
    );
    let nwc_node = node(&format!("o{}", nwc.id));
    assert_eq!(nwc_node.tag.as_deref(), Some("NWC"));
    assert_eq!(nwc_node.color.as_deref(), Some("#ff9900"));

    // A contractor with no recorded employer sits in the client team itself.
    let bo = person(v, "Bo");
    v.add_membership_as(bo, x_pay, None, Some(MembershipKind::Contractor))
        .unwrap();
    let l = v.landscape().unwrap();
    let bo_node = l.nodes.iter().find(|n| n.id == format!("p{bo}")).unwrap();
    assert_eq!(bo_node.parent, Some(format!("o{x_pay}")));
    assert!(!l.nodes.iter().any(|n| n.id.starts_with(&format!("g{bo}-"))));

    // Who to ask counts the external membership and says where she's from.
    let ranked = v.who_to_ask(Target::OrgUnit(x_pay), 10).unwrap();
    let a = ranked.iter().find(|c| c.person.id == ana).unwrap();
    assert!(
        a.reasons
            .iter()
            .any(|r| r == "External in team Payments (from NWC) (tech lead)"),
        "{:?}",
        a.reasons
    );
    let b = ranked.iter().find(|c| c.person.id == bo).unwrap();
    assert!(
        b.reasons.iter().any(|r| r == "Contractor in team Payments"),
        "{:?}",
        b.reasons
    );
    assert!(a.score >= b.score);
    assert_eq!(v.employer_of(ana).unwrap().as_deref(), Some("NWC"));
    assert_eq!(v.employer_of(bo).unwrap(), None);

    // Projects worked on by the client team: the external's team-mates know it.
    let checkout = project(v, "Checkout");
    v.add_project_member(checkout, bo, None).unwrap();
    let ranked = v.who_to_ask(Target::Project(checkout), 10).unwrap();
    let a = ranked.iter().find(|c| c.person.id == ana).unwrap();
    assert!(
        a.reasons
            .iter()
            .any(|r| r == "External in Payments (from NWC), which works on Checkout"),
        "{:?}",
        a.reasons
    );

    // Membership kind round-trips and can be changed.
    let ms = v.person_memberships(ana).unwrap();
    assert_eq!(
        ms.iter().find(|m| m.org_unit.id == x_pay).unwrap().kind,
        MembershipKind::External
    );
    v.set_membership_kind(ana, x_pay, MembershipKind::Employee)
        .unwrap();
    v.add_membership(ana, x_pay, None).unwrap(); // keeps the kind
    let ms = v.person_memberships(ana).unwrap();
    assert_eq!(
        ms.iter().find(|m| m.org_unit.id == x_pay).unwrap().kind,
        MembershipKind::Employee
    );
}

#[test]
fn org_unit_fields_are_saved_and_validated() {
    let f = new_vault();
    let v = &f.vault;
    let u = v
        .create_org_unit(&OrgUnitInput {
            name: " Platform ".into(),
            kind: OrgKind::Team,
            alias: " PLAT ".into(),
            description: "Runs the runtime".into(),
            location: "Lisbon".into(),
            link: "https://wiki.example/platform".into(),
            color: "#3FA7FF".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        (
            u.name.as_str(),
            u.alias.as_str(),
            u.location.as_str(),
            u.color.as_str()
        ),
        ("Platform", "PLAT", "Lisbon", "#3fa7ff")
    );
    assert_eq!(v.get_org_unit(u.id).unwrap(), u);
    let bad = OrgUnitInput {
        color: "blue".into(),
        ..OrgUnitInput {
            name: "X".into(),
            ..Default::default()
        }
    };
    assert!(matches!(v.create_org_unit(&bad), Err(Error::Invalid(_))));
    // Search finds units by alias.
    assert_eq!(v.search("plat", 10).unwrap().org_units.len(), 1);
    let ana = person(v, "Ana");
    v.add_membership(ana, u.id, None).unwrap();
    assert!(v
        .search("PLAT", 10)
        .unwrap()
        .people
        .iter()
        .any(|h| h.person.id == ana));
}

#[test]
fn landscape_positions_are_saved_per_mode_and_reset() {
    let f = new_vault();
    let v = &f.vault;
    let pos = |id: &str, x: f64, y: f64| NodePosition {
        id: id.into(),
        x,
        y,
    };
    v.save_landscape_positions("units", &[pos("p1", 10.0, 20.0), pos("o2", -5.5, 3.0)])
        .unwrap();
    v.save_landscape_positions("units", &[pos("p1", 11.0, 21.0), pos("x", f64::NAN, 0.0)])
        .unwrap();
    v.save_landscape_positions("free", &[pos("p1", 1.0, 1.0)])
        .unwrap();
    assert_eq!(
        v.landscape_positions("units").unwrap(),
        [pos("o2", -5.5, 3.0), pos("p1", 11.0, 21.0)]
    );
    v.reset_landscape_positions("units").unwrap();
    assert!(v.landscape_positions("units").unwrap().is_empty());
    assert_eq!(v.landscape_positions("free").unwrap().len(), 1);
    assert!(v.landscape_positions("other").is_err());
}

#[test]
fn teams_working_on_a_project_get_a_works_on_edge_and_ongoing_is_tagged() {
    let f = new_vault();
    let v = &f.vault;
    let t = unit(v, "Core", OrgKind::Team, None);
    let p = v
        .create_project(&ProjectInput {
            name: "Checkout".into(),
            ongoing: true,
            unit_ids: Some(vec![t]),
            ..Default::default()
        })
        .unwrap();
    let l = v.landscape().unwrap();
    let e = l.edges.iter().find(|e| e.kind == "works_on").unwrap();
    assert_eq!(
        (e.source.as_str(), e.target.clone()),
        (format!("o{t}").as_str(), format!("j{}", p.id))
    );
    let n = l
        .nodes
        .iter()
        .find(|n| n.id == format!("j{}", p.id))
        .unwrap();
    assert_eq!(n.tag.as_deref(), Some("ongoing"));
}

#[test]
fn former_teammates_get_a_colleague_line_unless_they_have_a_relationship() {
    let f = new_vault();
    let v = &f.vault;
    let t = unit(v, "Platform", OrgKind::Team, None);
    let (a, b, c) = (person(v, "A"), person(v, "B"), person(v, "C"));
    for p in [a, b, c] {
        v.add_membership(p, t, None).unwrap();
    }
    v.set_membership_period(a, t, None, Some("2025-03"))
        .unwrap();
    rel(v, a, c, 1);
    let l = v.landscape().unwrap();
    let col: Vec<_> = l.edges.iter().filter(|e| e.kind == "colleague").collect();
    assert_eq!(
        col.len(),
        1,
        "a–b only: b–c are current, a–c have a relationship"
    );
    assert_eq!(
        (col[0].source.clone(), col[0].target.clone()),
        (format!("p{a}"), format!("p{b}"))
    );
    assert_eq!(col[0].label.as_deref(), Some("Platform"));
    assert_eq!(col[0].until.as_deref(), Some("2025-03"));
}
