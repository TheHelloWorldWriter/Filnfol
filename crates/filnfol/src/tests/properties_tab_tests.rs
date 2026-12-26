//! Tests of the `properties_tab` module.

use super::*;

impl PropertiesTab {
    /// The size of the selected file, once it is read.
    pub fn size(&self) -> Option<u64> {
        match &self.details {
            Details::Item(item) => item.size,
            _ => None,
        }
    }

    /// The count of the selected folder, if there is one.
    pub fn count(&self) -> Option<&Entity<FolderCount>> {
        self.count.as_ref()
    }
}

/// Numbers agree with their nouns.
#[test]
fn contains_uses_the_right_plural() {
    let totals = FolderTotals { files: 1, folders: 0, ..Default::default() };
    assert_eq!(contains(totals), "1 file, 0 folders");
}

/// Only what was left out is mentioned.
#[test]
fn left_out_lists_reasons() {
    assert!(left_out(FolderTotals::default()).is_empty());
    let totals =
        FolderTotals { unreadable_folders: 1, online_only_folders: 2, ..Default::default() };
    assert_eq!(
        left_out(totals),
        [
            "Not included: 1 folder that could not be opened.",
            "Not included: the contents of 2 folders available only online.",
        ]
    );
}
