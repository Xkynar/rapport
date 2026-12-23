use rapport_core::*;

#[test]
fn defaults_when_missing_or_corrupt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    assert_eq!(Settings::load(&path), Settings::default());
    std::fs::write(&path, "{ not json").unwrap();
    assert_eq!(Settings::load(&path), Settings::default());
    let d = Settings::default();
    assert_eq!(
        (d.theme.as_str(), d.accent.as_str(), d.idle_minutes),
        ("dark", "pink", 5)
    );
}

#[test]
fn save_and_load_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nested").join("settings.json");
    let s = Settings {
        theme: "dark".into(),
        accent: "teal".into(),
        density: "compact".into(),
        idle_minutes: 30,
        lock_on_hide: true,
        landscape_show_topics: false,
        landscape_show_relationships: true,
        ai_access: true,
    };
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path), s);
    assert!(!path.with_extension("json.tmp").exists());
}

#[test]
fn invalid_values_are_rejected_on_save_and_reset_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    for bad in [
        Settings {
            theme: "neon".into(),
            ..Default::default()
        },
        Settings {
            accent: "#ff0000".into(),
            ..Default::default()
        },
        Settings {
            density: "tiny".into(),
            ..Default::default()
        },
        Settings {
            idle_minutes: 0,
            ..Default::default()
        },
        Settings {
            idle_minutes: 24 * 60 + 1,
            ..Default::default()
        },
    ] {
        assert!(matches!(bad.save(&path), Err(Error::Invalid(_))), "{bad:?}");
    }
    assert!(!path.exists());

    // Hand-edited file: bad fields fall back, good ones survive, missing ones default.
    std::fs::write(
        &path,
        r#"{"theme":"neon","accent":"lavender","idle_minutes":0}"#,
    )
    .unwrap();
    let s = Settings::load(&path);
    assert_eq!(s.theme, "dark");
    assert_eq!(s.accent, "lavender");
    assert_eq!(s.idle_minutes, 5);
    assert!(s.landscape_show_topics);
}
