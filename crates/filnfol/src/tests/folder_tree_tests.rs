//! Tests of the `folder_tree` module.

use super::*;

/// Entries from names; a trailing backslash marks a folder.
fn entries(names: &[&str]) -> Vec<Entry> {
    names
        .iter()
        .map(|name| Entry {
            name: name.trim_end_matches('\\').into(),
            is_folder: name.ends_with('\\'),
            modified: None,
        })
        .collect()
}

/// Reads a folder with the given result.
fn read(tree: &mut FolderTree, folder: &str, names: &[&str]) {
    let folder = NodeId::from(folder.to_owned());
    let read = tree.start_read(&folder);
    assert!(tree.finish_read(&folder, read, Ok(entries(names))));
}

/// Ids of rows and the rows nested in them.
fn ids(rows: &[TreeItem]) -> Vec<String> {
    rows.iter()
        .flat_map(|row| std::iter::once(row.id.to_string()).chain(ids(&row.children)))
        .collect()
}

/// A tree with an open folder `C:\a` that holds `b` and `c.txt`.
fn sample() -> FolderTree {
    let mut tree = FolderTree::new(PathBuf::from("C:\\"));
    read(&mut tree, "C:\\", &["a\\", "z.txt"]);
    read(&mut tree, "C:\\a", &["b\\", "c.txt"]);
    tree.set_open(&"C:\\a".into(), true);
    tree
}

/// Rows are nested as the folders are.
#[test]
fn rows_follow_folders() {
    assert_eq!(ids(&sample().rows()), ["C:\\a", "C:\\a\\b", "C:\\a\\c.txt", "C:\\z.txt"]);
}

/// The lines of a level go on as long as a row of that level follows.
#[test]
fn lines_end_at_the_last_row_of_a_level() {
    let mut tree = sample();
    assert_eq!(tree.followed_levels(&"C:\\a".into()), [true]);
    assert_eq!(tree.followed_levels(&"C:\\a\\b".into()), [true, true]);
    assert_eq!(tree.followed_levels(&"C:\\a\\c.txt".into()), [true, false]);
    assert_eq!(tree.followed_levels(&"C:\\z.txt".into()), [false]);

    read(&mut tree, "C:\\a\\b", &[]);
    tree.set_open(&"C:\\a\\b".into(), true);
    let rows = ids(&tree.rows());
    let note = rows.iter().find(|id| id.ends_with(NOTE_SUFFIX)).expect("no row says why");
    assert_eq!(tree.followed_levels(&NodeId::from(note.clone())), [true, true, false]);
}

/// Reading a folder again keeps what is open inside it.
#[test]
fn reading_again_keeps_open_folders() {
    let mut tree = sample();
    read(&mut tree, "C:\\", &["a\\", "new.txt"]);
    assert!(tree.is_open(&"C:\\a".into()));
    assert_eq!(ids(&tree.rows()), ["C:\\a", "C:\\a\\b", "C:\\a\\c.txt", "C:\\new.txt"]);
    assert!(tree.path(&"C:\\z.txt".into()).is_none());
}

/// A folder replaced by a file of the same name loses its contents.
#[test]
fn a_folder_can_become_a_file() {
    let mut tree = sample();
    read(&mut tree, "C:\\", &["a"]);
    assert_eq!(ids(&tree.rows()), ["C:\\a"]);
    assert!(!tree.is_folder(&"C:\\a".into()));
    assert!(tree.path(&"C:\\a\\b".into()).is_none());
}

/// A result that arrives after a newer read was started is dropped.
#[test]
fn old_results_are_dropped() {
    let mut tree = FolderTree::new(PathBuf::from("C:\\"));
    let root = tree.root().clone();
    let old = tree.start_read(&root);
    let new = tree.start_read(&root);
    assert!(!tree.finish_read(&root, old, Ok(entries(&["old"]))));
    assert!(tree.finish_read(&root, new, Ok(entries(&["new"]))));
    assert_eq!(ids(&tree.rows()), ["C:\\new"]);
}

/// A result from before a reset is dropped, even for the same drive.
#[test]
fn results_from_before_a_reset_are_dropped() {
    let mut tree = FolderTree::new(PathBuf::from("C:\\"));
    let root = tree.root().clone();
    let old = tree.start_read(&root);
    tree.reset(PathBuf::from("C:\\"));
    let new = tree.start_read(&root);
    assert!(!tree.finish_read(&root, old, Ok(entries(&["old"]))));
    assert!(tree.finish_read(&root, new, Ok(entries(&["new"]))));
}

/// Empty, slow and unreadable folders say so in a disabled row.
#[test]
fn folders_without_rows_say_why() {
    let mut tree = FolderTree::new(PathBuf::from("C:\\"));
    let root = tree.root().clone();
    let note = |tree: &FolderTree| {
        let rows = tree.rows();
        rows.first().map(|row| (row.label.to_string(), row.is_disabled()))
    };
    let first = tree.start_read(&root);
    assert_eq!(note(&tree), None);
    assert!(tree.mark_slow(&root, first));
    assert_eq!(note(&tree), Some(("Loading…".into(), true)));
    tree.finish_read(&root, first, Ok(Vec::new()));
    assert_eq!(note(&tree), Some(("Empty".into(), true)));
    assert!(!tree.mark_slow(&root, first));
    let second = tree.start_read(&root);
    tree.finish_read(&root, second, Err("Access is denied.".into()));
    assert_eq!(note(&tree), Some(("Access is denied.".into(), true)));
}

/// The nearest node is the item, a folder around it, or the drive.
#[test]
fn nearest_goes_up() {
    let tree = sample();
    let nearest = |path: &str| tree.nearest(Path::new(path));
    assert_eq!(nearest("C:\\a\\c.txt"), Some("C:\\a\\c.txt".into()));
    assert_eq!(nearest("C:\\a\\gone\\x.txt"), Some("C:\\a".into()));
    assert_eq!(nearest("C:\\gone"), None);
}

/// Only folders that can be seen open are listed, starting with the given one.
#[test]
fn open_folders_are_the_visible_ones() {
    let mut tree = sample();
    read(&mut tree, "C:\\a\\b", &["d\\"]);
    tree.set_open(&"C:\\a\\b\\d".into(), true);
    let root = tree.root().clone();
    assert_eq!(tree.open_folders(&root), ["C:\\", "C:\\a"]);
    tree.set_open(&"C:\\a\\b".into(), true);
    assert_eq!(tree.open_folders(&root), ["C:\\", "C:\\a", "C:\\a\\b", "C:\\a\\b\\d"]);
    assert!(tree.is_inside(&"C:\\a\\b\\d".into(), &"C:\\a".into()));
    assert!(!tree.is_inside(&"C:\\a".into(), &"C:\\a".into()));
}

/// Two names that look the same as text stay two rows.
#[test]
fn names_that_look_the_same_stay_apart() {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    let mut tree = FolderTree::new(PathBuf::from("C:\\"));
    let root = tree.root().clone();
    let names = [0xD800, 0xD801].map(|unit| Entry {
        name: OsString::from_wide(&[unit]),
        is_folder: false,
        modified: None,
    });
    let read = tree.start_read(&root);
    tree.finish_read(&root, read, Ok(names.to_vec()));
    let ids = ids(&tree.rows());
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
}
