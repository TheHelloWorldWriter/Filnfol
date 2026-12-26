//! How drives are named and shown in the drive picker.

use std::sync::Arc;

use filnfol_core::drives::DriveSummary;
use gpui_kit::component::h_flex;
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::{
    AnyElement, App, IntoElement, ParentElement as _, Pixels, RenderImage, SharedString,
    Styled as _, Window, div, img, px,
};

use crate::{look, strings};

/// Width and height of the icon of a drive.
pub const ICON_SIZE: Pixels = px(16.);

/// A drive in the picker.
#[derive(Clone, Debug, PartialEq)]
pub struct DriveChoice {
    /// The drive letter.
    letter: char,
    /// Kind and label, once the drive has answered.
    summary: Option<DriveSummary>,
    /// Its Windows icon, once it is loaded.
    icon: Option<Arc<RenderImage>>,
}

impl DriveChoice {
    /// A drive that has not answered yet.
    pub fn new(letter: char) -> Self {
        Self { letter, summary: None, icon: None }
    }

    /// The drive letter.
    pub fn letter(&self) -> char {
        self.letter
    }

    /// Fills in what the drive answered.
    pub fn set_summary(&mut self, summary: DriveSummary) {
        self.summary = Some(summary);
    }

    /// Sets the icon and returns the one it replaces.
    pub fn set_icon(&mut self, icon: Arc<RenderImage>) -> Option<Arc<RenderImage>> {
        self.icon.replace(icon)
    }

    /// Name and letter, such as `Windows (C:)`. A drive without a name goes by its kind.
    pub fn name(&self) -> SharedString {
        let letter = self.letter;
        match &self.summary {
            Some(DriveSummary { label: Some(label), .. }) => format!("{label} ({letter}:)").into(),
            Some(DriveSummary { kind, .. }) => {
                format!("{} ({letter}:)", strings::drive_kind(*kind)).into()
            }
            None => format!("{letter}:").into(),
        }
    }

    /// What kind of drive it is, unless `name` already says so.
    pub fn kind_note(&self) -> Option<&'static str> {
        self.summary
            .as_ref()
            .filter(|summary| summary.label.is_some())
            .map(|summary| strings::drive_kind(summary.kind))
    }

    /// The icon and name on one line.
    fn line(&self) -> AnyElement {
        let icon = self.icon.clone().map(|icon| img(icon).size_full());
        h_flex()
            .gap_2()
            .min_w_0()
            .text_size(look::TEXT_SIZE)
            .child(div().flex_none().size(ICON_SIZE).children(icon))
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

#[cfg(test)]
#[path = "tests/drive_picker_tests.rs"]
mod tests;
