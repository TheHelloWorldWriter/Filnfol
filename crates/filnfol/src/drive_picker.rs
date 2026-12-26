//! How drives are named and shown in the drive picker.

use filnfol_core::drives::{DriveKind, DriveSummary};
use gpui_kit::assets::IconName;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
};

/// A drive in the picker.
#[derive(Clone, Debug, PartialEq)]
pub struct DriveChoice {
    /// The drive letter.
    letter: char,
    /// Kind and label, once the drive has answered.
    summary: Option<DriveSummary>,
}

impl DriveChoice {
    /// A drive that has not answered yet.
    pub fn new(letter: char) -> Self {
        Self { letter, summary: None }
    }

    /// The drive letter.
    pub fn letter(&self) -> char {
        self.letter
    }

    /// Fills in what the drive answered.
    pub fn set_summary(&mut self, summary: DriveSummary) {
        self.summary = Some(summary);
    }

    /// Name and letter, such as `Windows (C:)`. A drive without a name goes by its kind.
    pub fn name(&self) -> SharedString {
        let letter = self.letter;
        match &self.summary {
            Some(DriveSummary { label: Some(label), .. }) => format!("{label} ({letter}:)").into(),
            Some(DriveSummary { kind, .. }) => format!("{} ({letter}:)", kind_name(*kind)).into(),
            None => format!("{letter}:").into(),
        }
    }

    /// What kind of drive it is, unless `name` already says so.
    pub fn kind_note(&self) -> Option<&'static str> {
        self.summary
            .as_ref()
            .filter(|summary| summary.label.is_some())
            .map(|summary| kind_name(summary.kind))
    }

    /// The icon and name on one line.
    fn line(&self) -> AnyElement {
        let kind = self.summary.as_ref().map(|summary| summary.kind);
        h_flex()
            .gap_2()
            .min_w_0()
            .child(Icon::new(kind_icon(kind)).small())
            .child(div().truncate().child(self.name()))
            .into_any_element()
    }
}

impl SearchableListItem for DriveChoice {
    type Value = char;

    fn title(&self) -> SharedString {
        self.name()
    }

    fn display_title(&self) -> Option<AnyElement> {
        Some(self.line())
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.line()
    }

    fn value(&self) -> &char {
        &self.letter
    }
}

/// The name of a kind of drive.
pub fn kind_name(kind: DriveKind) -> &'static str {
    match kind {
        DriveKind::Fixed => "Local disk",
        DriveKind::Removable => "Removable drive",
        DriveKind::Network => "Network drive",
        DriveKind::Optical => "Optical drive",
        DriveKind::RamDisk => "RAM disk",
        DriveKind::Unknown => "Drive",
    }
}

/// The icon of a kind of drive.
fn kind_icon(kind: Option<DriveKind>) -> IconName {
    match kind {
        Some(DriveKind::Removable) => IconName::Usb,
        Some(DriveKind::Network) => IconName::Network,
        Some(DriveKind::Optical) => IconName::Disc,
        Some(DriveKind::RamDisk) => IconName::MemoryStick,
        _ => IconName::HardDrive,
    }
}

#[cfg(test)]
mod tests {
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
}
