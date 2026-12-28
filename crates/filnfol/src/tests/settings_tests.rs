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
        window_position: Some(WindowPosition { x: -900., y: 12.5, monitor: "second".into() }),
        ..Settings::default()
    };
    settings.save(&file).unwrap();
    assert_eq!(Settings::load(&file), settings);

    // Saving again replaces the file and leaves nothing else behind.
    Settings::default().save(&file).unwrap();
    assert_eq!(Settings::load(&file), Settings::default());
    assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
}

/// Only a settings file beside the exe makes the app portable.
#[test]
fn a_file_beside_the_exe_means_portable() {
    let exe_folder = tempfile::tempdir().unwrap();
    let profile = Path::new("profile");
    let choose = |profile| Settings::choose_file(Some(exe_folder.path()), profile);
    let installed = profile.join("The Hello World Writer").join("Filnfol").join(FILE_NAME);
    assert_eq!(choose(Some(profile)), Some(installed));
    assert_eq!(choose(None), None);

    let marker = exe_folder.path().join(FILE_NAME);
    fs::write(&marker, "{}").unwrap();
    assert_eq!(choose(Some(profile)), Some(marker.clone()));
    assert_eq!(Settings::load(&marker), Settings::default());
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
