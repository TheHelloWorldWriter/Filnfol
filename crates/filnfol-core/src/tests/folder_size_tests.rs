//! Tests of the `folder_size` module.

use std::process::Command;

use tempfile::TempDir;
use windows::Win32::System::SystemServices::{
    IO_REPARSE_TAG_CLOUD_1, IO_REPARSE_TAG_MOUNT_POINT, IO_REPARSE_TAG_SYMLINK,
};

use super::*;
use crate::test_support::{junction, run};

/// Counts a folder without cancelling.
fn totals(folder: &Path) -> FolderTotals {
    count(folder, &CountProgress::default()).unwrap()
}

/// Three files of 100,000, 50 and 0 bytes in two nested folders.
fn sample() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    let inner = folder.path().join("outer").join("inner");
    fs::create_dir_all(&inner).unwrap();
    fs::write(folder.path().join("large.bin"), [1; 100_000]).unwrap();
    fs::write(folder.path().join("outer").join("small.txt"), [1; 50]).unwrap();
    fs::write(inner.join("empty.txt"), "").unwrap();
    folder
}

/// Files and folders at every level are counted, without the folder itself.
#[test]
fn nested_folders() {
    let folder = sample();
    let totals = totals(folder.path());
    assert_eq!((totals.size, totals.files, totals.folders), (100_050, 3, 2));
    assert!(totals.size_on_disk > 0);
    assert_eq!((totals.unreadable_folders, totals.online_only_folders), (0, 0));
}

/// The size on disk is the sum of what the details of each file say.
#[test]
fn size_on_disk_matches_the_details() {
    let folder = sample();
    // Some file systems do not compress, and then the comparison still holds.
    let _ = Command::new("compact").arg("/c").arg(folder.path().join("large.bin")).output();
    let files = ["large.bin", r"outer\small.txt", r"outer\inner\empty.txt"];
    let expected = files
        .iter()
        .map(|file| crate::details::details(&folder.path().join(file)).unwrap())
        .map(|details| details.size_on_disk.unwrap())
        .sum();
    assert_eq!(totals(folder.path()).size_on_disk, expected);
}

/// Programs compressed by Windows take space, although their folder says they do not.
#[test]
fn compressed_program() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("program.bin");
    fs::write(&file, vec![b'a'; 1_000_000]).unwrap();
    let output = Command::new("compact").args(["/c", "/exe"]).arg(&file).output().unwrap();
    if !output.status.success() {
        return; // Not every file system can do this.
    }
    let totals = totals(folder.path());
    assert_eq!(totals.size, 1_000_000);
    assert!(totals.size_on_disk > 0 && totals.size_on_disk < 1_000_000, "{totals:?}");
}

/// Files that NTFS keeps inside its file table take no space of their own.
#[test]
fn tiny_files() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiny.txt");
    fs::write(&path, [1; 100]).unwrap();
    let allocated = win32::allocation_size(&win32::verbatim(&path)).unwrap();
    if allocated >= win32::cluster_size(folder.path()).unwrap() {
        return; // Other file systems give every file a cluster.
    }
    let totals = totals(folder.path());
    assert_eq!((totals.size, totals.size_on_disk), (100, 0));
}

/// More items than fit in the buffer are all counted, once.
#[test]
fn large_folder() {
    let folder = tempfile::tempdir().unwrap();
    for index in 0..2_000 {
        fs::write(folder.path().join(format!("a rather long name {index:050}")), "1").unwrap();
    }
    let totals = totals(folder.path());
    assert_eq!((totals.files, totals.size), (2_000, 2_000));
}

/// A junction is not counted or entered, unless it is the folder to count.
#[test]
fn junctions() {
    let folder = sample();
    let link = folder.path().join("link");
    junction(&link, &folder.path().join("outer"));
    let all = totals(folder.path());
    assert_eq!((all.size, all.files, all.folders), (100_050, 3, 2));
    let inside = totals(&link);
    assert_eq!((inside.size, inside.files, inside.folders), (50, 2, 1));
}

/// Every name of a file with hard links counts.
#[test]
fn hard_links() {
    let folder = sample();
    fs::hard_link(folder.path().join("large.bin"), folder.path().join("second.bin")).unwrap();
    let totals = totals(folder.path());
    assert_eq!((totals.size, totals.files), (200_050, 4));
}

/// A cancelled count has no result.
#[test]
fn cancelled() {
    let folder = sample();
    let progress = CountProgress::default();
    assert!(!progress.is_cancelled());
    progress.cancel();
    assert!(progress.is_cancelled());
    assert_eq!(count(folder.path(), &progress), None);
    assert_eq!(progress.totals(), FolderTotals::default());
}

/// A folder that does not exist counts as unreadable.
#[test]
fn missing_folder() {
    let expected = FolderTotals { unreadable_folders: 1, ..Default::default() };
    assert_eq!(totals(&std::env::temp_dir().join("filnfol-no-such-item")), expected);
}

/// A folder without permission is counted and reported, and the rest is still counted.
#[test]
fn unreadable_folder() {
    let folder = sample();
    let locked = folder.path().join("outer").join("inner");
    let everyone = "*S-1-1-0";
    run(Command::new("icacls").arg(&locked).args(["/deny", &format!("{everyone}:(RD)")]));
    let (all, alone) = (totals(folder.path()), totals(&locked));
    run(Command::new("icacls").arg(&locked).args(["/remove:d", everyone]));
    assert_eq!((all.size, all.files, all.folders), (100_050, 2, 2));
    assert_eq!(all.unreadable_folders, 1);
    assert_eq!(alone, FolderTotals { unreadable_folders: 1, ..Default::default() });
}

/// Paths over 260 characters and names that end with a dot or a space work.
#[test]
fn unusual_paths() {
    let folder = tempfile::tempdir().unwrap();
    let deep = folder.path().join("d".repeat(200)).join("e".repeat(200)).join("dot.");
    fs::create_dir_all(win32::verbatim(&deep)).unwrap();
    fs::write(win32::verbatim(&deep.join("spaced ")), [1; 10]).unwrap();
    let all = totals(folder.path());
    assert_eq!((all.size, all.files, all.folders), (10, 1, 3));
    assert_eq!(all.unreadable_folders, 0);
    assert_eq!(totals(&deep).files, 1);
}

/// Reading with the standard library finds the same items, with sizes in whole clusters.
#[test]
fn reading_one_by_one() {
    let folder = sample();
    junction(&folder.path().join("link"), &folder.path().join("outer"));
    let path = win32::verbatim(folder.path());
    let cluster_size = OnceCell::new();
    let summary = |items: Items| {
        let mut items: Vec<_> = items
            .map(|item| item.unwrap())
            .map(|item| (item.name.clone(), item.kind, item.size))
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));
        items
    };
    let mut buffer = vec![0; BUFFER_LENGTH];
    let batches = summary(Box::new(BatchReader::open(&path, &mut buffer).unwrap()));
    assert_eq!(summary(read_one_by_one(&path, &cluster_size).unwrap()), batches);
    assert_eq!(batches.len(), 3);

    let large = read_one_by_one(&path, &cluster_size).unwrap().find_map(|item| {
        item.ok().filter(|item| item.name == "large.bin").map(|item| item.allocated)
    });
    assert_eq!(large, Some(100_000_u64.next_multiple_of(win32::cluster_size(&path).unwrap())));
}

/// Only links and folders that exist only online are left out.
#[test]
fn kinds() {
    let folder = FILE_ATTRIBUTE_DIRECTORY.0;
    let reparse = FILE_ATTRIBUTE_REPARSE_POINT.0;
    assert!(is_link(folder | reparse, IO_REPARSE_TAG_MOUNT_POINT));
    assert!(is_link(folder | reparse, IO_REPARSE_TAG_SYMLINK));
    assert!(!is_link(folder | reparse, IO_REPARSE_TAG_CLOUD_1));
    // Without the attribute, the tag means nothing.
    assert!(!is_link(folder, IO_REPARSE_TAG_SYMLINK));

    assert_eq!(kind(0, false), Kind::File);
    assert_eq!(kind(reparse, true), Kind::File);
    assert_eq!(kind(folder | reparse, false), Kind::Folder);
    assert_eq!(kind(folder | reparse, true), Kind::FolderLink);
    let online_only = folder | FILE_ATTRIBUTE_RECALL_ON_OPEN.0;
    assert_eq!(kind(online_only, false), Kind::OnlineOnlyFolder);
}
