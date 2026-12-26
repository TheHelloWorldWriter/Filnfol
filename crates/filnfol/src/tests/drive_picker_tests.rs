//! Tests of the `drive_picker` module.

use filnfol_core::drives::DriveKind;

use super::*;

/// A drive is named by its letter, then by its kind or label.
#[test]
fn names() {
    let mut drive = DriveChoice::new('E');
    assert_eq!(drive.name(), "E:");
    assert_eq!(drive.kind_note(), None);
    let kind = DriveKind::Removable;
    drive.set_summary(DriveSummary { letter: 'E', kind, label: None });
    assert_eq!(drive.name(), "Removable drive (E:)");
    assert_eq!(drive.kind_note(), None);
    drive.set_summary(DriveSummary { letter: 'E', kind, label: Some("Photos".into()) });
    assert_eq!(drive.name(), "Photos (E:)");
    assert_eq!(drive.kind_note(), Some("Removable drive"));
}
