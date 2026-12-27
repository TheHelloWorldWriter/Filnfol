//! Tests of the `drives` module.

use super::*;

/// The letter of the drive that holds Windows.
fn system_drive() -> char {
    std::env::var("SystemDrive").unwrap().chars().next().unwrap().to_ascii_uppercase()
}

/// The drive that holds Windows is listed, once.
#[test]
fn letters_include_the_system_drive() {
    let letters = letters();
    assert_eq!(letters.iter().filter(|&&letter| letter == system_drive()).count(), 1);
    assert!(letters.is_sorted());
}

/// Roots end with a backslash, or they would mean the current folder of the drive.
#[test]
fn root_is_a_full_path() {
    assert_eq!(root('C').as_os_str(), r"C:\");
    assert!(root('C').is_absolute());
}

/// The numbers of the system drive fit together.
#[test]
fn details_of_the_system_drive() {
    let details = details(system_drive()).unwrap();
    assert_eq!(details.kind, DriveKind::Fixed);
    assert_eq!(details.label, summary(system_drive()).label);
    assert!(!details.file_system.is_empty());
    assert!(details.bytes_per_cluster().is_power_of_two());
    assert!(details.free_bytes() > 0 && details.free_bytes() < details.total_bytes());
    assert_eq!(details.used_bytes() + details.free_bytes(), details.total_bytes());
}

/// Totals do not overflow 32 bits.
#[test]
fn totals_of_a_large_drive() {
    let details = DriveDetails {
        kind: DriveKind::Fixed,
        label: None,
        file_system: "NTFS".into(),
        sectors_per_cluster: 8,
        bytes_per_sector: 512,
        total_clusters: 6_000_000_000,
        free_clusters: 5_000_000_000,
    };
    assert_eq!(details.total_bytes(), 24_576_000_000_000);
    assert_eq!(details.used_bytes(), 4_096_000_000_000);
}

/// A letter without a drive has a summary but no details.
#[test]
fn missing_drive() {
    let used = letters();
    let Some(letter) = ('A'..='Z').find(|letter| !used.contains(letter)) else { return };
    let expected = DriveSummary { letter, kind: DriveKind::Unknown, label: None };
    assert_eq!(summary(letter), expected);
    assert!(details(letter).is_err());
}

/// The error mode is added to what was set before.
#[test]
fn error_boxes_are_disabled() {
    disable_system_error_boxes();
    // SAFETY: the call has no requirements.
    let mode = unsafe { GetErrorMode() };
    assert_eq!(mode & SEM_FAILCRITICALERRORS.0, SEM_FAILCRITICALERRORS.0);
}

/// Only paths on a drive have a letter.
#[test]
fn letters_of_paths() {
    assert_eq!(letter_of(Path::new(r"d:\folder")), Some('D'));
    assert_eq!(letter_of(Path::new(r"\\?\C:\folder")), Some('C'));
    assert_eq!(letter_of(Path::new(r"\\server\share\folder")), None);
    assert_eq!(letter_of(Path::new("folder")), None);
}
