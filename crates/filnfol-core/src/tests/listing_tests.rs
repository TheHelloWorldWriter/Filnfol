//! Tests of the `listing` module.

use std::time::Duration;

use super::*;

/// An entry modified some seconds after the start of 1970.
fn entry(name: &str, is_folder: bool, seconds: u64) -> Entry {
    let modified = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds));
    Entry { name: name.into(), is_folder, modified }
}

/// The names of files in the order in which they are sorted.
fn sorted(entries: &[Entry], key: SortKey, descending: bool) -> Vec<String> {
    sort(entries.to_vec(), SortOrder { key, descending })
        .into_iter()
        .map(|entry| entry.name.into_string().unwrap())
        .collect()
}

/// Numbers are in order, case does not matter, and folders come first in both directions.
#[test]
fn sort_by_name() {
    let entries = [
        entry("file10.txt", false, 1),
        entry("File2.txt", false, 2),
        entry("b", true, 3),
        entry("file1.txt", false, 4),
        entry("A", true, 5),
    ];
    let ascending = sorted(&entries, SortKey::Name, false);
    assert_eq!(ascending, ["A", "b", "file1.txt", "File2.txt", "file10.txt"]);
    let descending = sorted(&entries, SortKey::Name, true);
    assert_eq!(descending, ["b", "A", "file10.txt", "File2.txt", "file1.txt"]);
}

/// Files sort by extension and then by name; dots in folder names mean nothing.
#[test]
fn sort_by_type() {
    let entries = [
        entry("b.txt", false, 1),
        entry("a.TXT", false, 2),
        entry("z.doc", false, 3),
        entry("none", false, 4),
        entry("a.z", true, 5),
        entry("b.a", true, 6),
    ];
    let ascending = sorted(&entries, SortKey::Type, false);
    assert_eq!(ascending, ["a.z", "b.a", "none", "z.doc", "a.TXT", "b.txt"]);
    let descending = sorted(&entries, SortKey::Type, true);
    assert_eq!(descending, ["b.a", "a.z", "b.txt", "a.TXT", "z.doc", "none"]);
}

/// Items with the same date sort by name.
#[test]
fn sort_by_date() {
    let entries = [
        entry("c", false, 1),
        entry("b", false, 2),
        entry("a", false, 2),
        entry("folder", true, 9),
    ];
    assert_eq!(sorted(&entries, SortKey::Modified, false), ["folder", "c", "a", "b"]);
    assert_eq!(sorted(&entries, SortKey::Modified, true), ["folder", "b", "a", "c"]);
}

/// Names that differ only in case, possible in some folders, still have a fixed order.
#[test]
fn names_that_differ_only_in_case() {
    let (upper, lower) = (entry("NAME", false, 1), entry("name", false, 1));
    let expected = ["NAME", "name"];
    assert_eq!(sorted(&[upper.clone(), lower.clone()], SortKey::Name, false), expected);
    assert_eq!(sorted(&[lower, upper], SortKey::Name, false), expected);
}

/// Real folders are read with their exact names, and junctions are folders.
#[test]
fn list_a_folder() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["file.txt", "dotted.", "spaced "] {
        fs::write(win32::verbatim(&folder.path().join(name)), "text").unwrap();
    }
    fs::create_dir(folder.path().join("sub")).unwrap();
    crate::test_support::junction(&folder.path().join("link"), &folder.path().join("sub"));

    let entries = list(folder.path(), SortOrder::default()).unwrap();
    let names: Vec<_> = entries.iter().map(|entry| entry.name.to_str().unwrap()).collect();
    assert_eq!(names, ["link", "sub", "dotted.", "file.txt", "spaced "]);
    assert!(entries.iter().take(2).all(|entry| entry.is_folder));
    assert!(entries.iter().skip(2).all(|entry| !entry.is_folder));
    assert!(entries.iter().all(|entry| entry.modified.is_some()));

    // The folder itself is entered even if it is a link.
    assert_eq!(list(&folder.path().join("link"), SortOrder::default()).unwrap(), []);
}

/// A folder that is missing, or a file, cannot be listed.
#[test]
fn list_something_else() {
    let folder = tempfile::tempdir().unwrap();
    let missing = list(&folder.path().join("missing"), SortOrder::default());
    assert_eq!(missing.unwrap_err().kind(), io::ErrorKind::NotFound);
    let file = folder.path().join("file.txt");
    fs::write(&file, "text").unwrap();
    assert!(list(&file, SortOrder::default()).is_err());
}
