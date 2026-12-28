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

/// Copied figures of a folder say that they are not final while it is counted.
#[gpui_kit::test]
fn copied_figures_say_when_they_are_not_final(cx: &mut gpui_kit::TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("a.txt"), "12345").unwrap();
    let tab = cx.new(|_| PropertiesTab::new(true, true));
    tab.update(cx, |tab, cx| {
        tab.selection = Selection::Item { path: folder.path().to_owned(), is_folder: true };
        tab.start_count(cx);
    });
    let size = |cx: &mut gpui_kit::TestAppContext| {
        tab.read_with(cx, |tab, cx| {
            let rows = tab.copied_rows(cx);
            rows.into_iter().find(|(name, _)| *name == text::SIZE).unwrap().1
        })
    };
    assert_eq!(size(cx), "0 bytes, still counting");
    cx.run_until_parked();
    assert_eq!(size(cx), "5 bytes");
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
