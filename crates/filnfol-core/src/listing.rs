//! The contents of one folder, sorted.

use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::SystemTime;

use windows::Win32::Foundation::LPARAM;
use windows::Win32::Globalization::{
    LCMAP_SORTKEY, LCMapStringEx, LINGUISTIC_IGNORECASE, SORT_DIGITSASNUMBERS,
};
use windows::core::PCWSTR;

use crate::times::ItemTimes;
use crate::win32;

/// One item of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The name exactly as it is stored.
    pub name: OsString,
    /// Whether the item is a folder, a junction or a link to a folder.
    pub is_folder: bool,
    /// When the item was last modified, or `None` when the file system does not say.
    pub modified: Option<SystemTime>,
}

/// What a folder is sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SortKey {
    /// The name, with numbers in order and ignoring case.
    #[default]
    Name,
    /// The extension, then the name. Folders sort by name.
    Type,
    /// The date modified, then the name.
    Modified,
}

/// How a folder is sorted. By default, by name in ascending order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SortOrder {
    /// What to sort by.
    pub key: SortKey,
    /// Whether to reverse the order.
    pub descending: bool,
}

/// The contents of one folder, sorted, folders first in either direction.
pub fn list(folder: &Path, order: SortOrder) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(win32::verbatim(folder))? {
        let entry = entry?;
        // This does not touch the disk again: Windows gave it together with the name.
        let metadata = entry.metadata()?;
        entries.push(Entry {
            name: entry.file_name(),
            is_folder: win32::is_folder(&metadata),
            modified: ItemTimes::from(&metadata).modified,
        });
    }
    Ok(sort(entries, order))
}

/// What Windows compares instead of names, computed once per entry.
struct TextKeys {
    /// The key of the extension. Empty for folders, and unless sorting by type.
    extension: Vec<u8>,
    /// The key of the whole name.
    name: Vec<u8>,
}

/// Sorts entries, folders first in either direction.
fn sort(entries: Vec<Entry>, order: SortOrder) -> Vec<Entry> {
    let mut keyed: Vec<(TextKeys, Entry)> = entries
        .into_iter()
        .map(|entry| {
            let extension = match order.key {
                SortKey::Type if !entry.is_folder => Path::new(&entry.name).extension(),
                _ => None,
            };
            let extension = extension.map(sort_key).unwrap_or_default();
            (TextKeys { extension, name: sort_key(&entry.name) }, entry)
        })
        .collect();
    keyed.sort_unstable_by(|(a_keys, a), (b_keys, b)| {
        let by_key = match order.key {
            SortKey::Name => Ordering::Equal,
            SortKey::Type => a_keys.extension.cmp(&b_keys.extension),
            SortKey::Modified => a.modified.cmp(&b.modified),
        };
        // Different names can have the same key, so the names themselves decide in the end.
        let ascending =
            by_key.then_with(|| a_keys.name.cmp(&b_keys.name)).then_with(|| a.name.cmp(&b.name));
        let ordering = if order.descending { ascending.reverse() } else { ascending };
        b.is_folder.cmp(&a.is_folder).then(ordering)
    });
    keyed.into_iter().map(|(_, entry)| entry).collect()
}

/// Bytes that compare the way Explorer orders the texts. Empty if Windows cannot make them.
fn sort_key(text: &OsStr) -> Vec<u8> {
    let text: Vec<u16> = text.encode_wide().collect();
    if text.is_empty() {
        return Vec::new();
    }
    let flags = LCMAP_SORTKEY | LINGUISTIC_IGNORECASE.0 | SORT_DIGITSASNUMBERS.0;
    let map = |buffer: Option<&mut [u16]>| {
        // SAFETY: the slices are passed with their lengths. For sort keys Windows counts the
        // buffer in bytes, so it uses at most half of it.
        let size = unsafe {
            LCMapStringEx(PCWSTR::null(), flags, &text, buffer, None, None, LPARAM::default())
        };
        usize::try_from(size).unwrap_or(0)
    };
    let mut buffer = vec![0; map(None)];
    let size = map(Some(&mut buffer));
    buffer.iter().flat_map(|unit| unit.to_ne_bytes()).take(size).collect()
}

#[cfg(test)]
mod tests {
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
}
