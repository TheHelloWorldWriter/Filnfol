//! Tests of the `settings` module.

use super::*;

/// Saved settings come back the same.
#[test]
fn round_trip() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("new").join("settings.json");
    let settings = Settings {
        sort_by: SortKey::Modified,
        sort_descending: true,
        panel_width: 321.5,
        ..Settings::default()
    };
    settings.save(&file).unwrap();
    assert_eq!(Settings::load(&file), settings);
}

/// Missing and damaged files, and missing values, give defaults.
#[test]
fn falls_back_to_defaults() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("settings.json");
    assert_eq!(Settings::load(&file), Settings::default());
    fs::write(&file, "{ not json").unwrap();
    assert_eq!(Settings::load(&file), Settings::default());
    fs::write(&file, r#"{ "show_icon": false }"#).unwrap();
    assert_eq!(Settings::load(&file), Settings { show_icon: false, ..Settings::default() });
}
