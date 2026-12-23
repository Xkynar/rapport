mod common;

use common::*;
use rapport_core::*;

#[test]
fn create_then_reopen_with_same_password() {
    let f = new_vault();
    let id = person(&f.vault, "Ada");
    let path = f.path();
    f.vault.close().unwrap();

    let v = Vault::open(&path, PW).unwrap();
    assert_eq!(v.get_person(id).unwrap().name, "Ada");
}

#[test]
fn wrong_password_is_rejected() {
    let f = new_vault();
    let path = f.path();
    f.vault.close().unwrap();
    assert!(matches!(
        Vault::open(&path, "nope"),
        Err(Error::WrongPassword)
    ));
    // ...and the right one still works afterwards.
    Vault::open(&path, PW).unwrap();
}

#[test]
fn file_on_disk_is_encrypted() {
    let f = new_vault();
    let id = person(&f.vault, "Zebulon Quixotic");
    f.vault
        .update_person(
            id,
            &PersonInput {
                notes: "secret-marker-xyz".into(),
                ..PersonInput::named("Zebulon Quixotic")
            },
        )
        .unwrap();
    let path = f.path();
    f.vault.close().unwrap();

    let bytes = std::fs::read(&path).unwrap();
    assert!(
        !bytes.starts_with(b"SQLite format 3"),
        "plain SQLite header found"
    );
    let hay = String::from_utf8_lossy(&bytes);
    assert!(!hay.contains("Zebulon"));
    assert!(!hay.contains("secret-marker-xyz"));
}

#[test]
fn plain_sqlite_file_is_not_a_vault() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plain.txt");
    std::fs::write(
        &path,
        b"definitely not a database, just some bytes padding padding padding",
    )
    .unwrap();
    assert!(matches!(Vault::open(&path, PW), Err(Error::WrongPassword)));
}

#[test]
fn create_refuses_to_overwrite() {
    let f = new_vault();
    let path = f.path();
    assert!(matches!(
        Vault::create(&path, PW),
        Err(Error::AlreadyExists(_))
    ));
}

#[test]
fn open_missing_file_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        Vault::open(dir.path().join("nope.vault"), PW),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn empty_password_is_rejected_and_leaves_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.vault");
    assert!(matches!(Vault::create(&path, ""), Err(Error::Invalid(_))));
    assert!(!path.exists());
}

#[test]
fn change_password_reencrypts() {
    let f = new_vault();
    person(&f.vault, "Ada");
    f.vault.change_password("new password").unwrap();
    assert!(f.vault.change_password("").is_err());
    let path = f.path();
    f.vault.close().unwrap();

    assert!(matches!(Vault::open(&path, PW), Err(Error::WrongPassword)));
    let v = Vault::open(&path, "new password").unwrap();
    assert_eq!(v.list_people().unwrap().len(), 1);
}

#[test]
fn reopening_does_not_rerun_migrations() {
    let f = new_vault();
    let path = f.path();
    person(&f.vault, "Ada");
    f.vault.close().unwrap();
    for _ in 0..3 {
        let v = Vault::open(&path, PW).unwrap();
        assert_eq!(v.list_people().unwrap().len(), 1);
    }
}
