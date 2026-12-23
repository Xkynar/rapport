#![allow(dead_code)]

use rapport_core::*;
use tempfile::TempDir;

pub const PW: &str = "correct horse battery staple";

pub struct Fixture {
    pub dir: TempDir,
    pub vault: Vault,
}

impl Fixture {
    pub fn path(&self) -> std::path::PathBuf {
        self.dir.path().join("test.vault")
    }
}

pub fn new_vault() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::create(dir.path().join("test.vault"), PW).unwrap();
    Fixture { dir, vault }
}

pub fn person(v: &Vault, name: &str) -> i64 {
    v.create_person(&PersonInput::named(name)).unwrap().id
}

pub fn rel(v: &Vault, from: i64, to: i64, sentiment: i64) {
    v.upsert_relationship(&RelationshipInput {
        a_id: from,
        b_id: to,
        kind: "colleague".into(),
        sentiment,
        notes: String::new(),
    })
    .unwrap();
}

pub fn unit(v: &Vault, name: &str, kind: OrgKind, parent: Option<i64>) -> i64 {
    v.create_org_unit(&OrgUnitInput {
        name: name.into(),
        kind,
        parent_id: parent,
        notes: String::new(),
        ..Default::default()
    })
    .unwrap()
    .id
}

pub fn project(v: &Vault, name: &str) -> i64 {
    v.create_project(&ProjectInput {
        name: name.into(),
        ..Default::default()
    })
    .unwrap()
    .id
}

pub fn names(people: &[PersonRef]) -> Vec<&str> {
    people.iter().map(|p| p.name.as_str()).collect()
}
