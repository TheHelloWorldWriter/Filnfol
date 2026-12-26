//! Tests of the `folder_count` module.

use gpui_kit::TestAppContext;

use super::*;

/// A count that nobody shows any more is told to stop.
#[gpui_kit::test]
fn dropping_cancels(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let count = cx.new(|cx| FolderCount::new(folder.path().to_path_buf(), cx));
    let progress = count.read_with(cx, |count, _| count.progress.clone());
    assert!(!progress.is_cancelled());
    drop(count);
    // Dropped entities are released at the end of an update.
    cx.update(|_| ());
    assert!(progress.is_cancelled());
}
