//! The classic attributes of files and folders.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_ARCHIVE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_NORMAL,
    FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM, FILE_FLAGS_AND_ATTRIBUTES, SetFileAttributesW,
};
use windows::core::HSTRING;

use crate::win32;

/// The attributes that can be shown and, apart from `directory`, changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Attributes {
    /// Ready for archiving: set by Windows when a file changes.
    pub archive: bool,
    /// Left out of ordinary folder listings.
    pub hidden: bool,
    /// Protected from changes. On a folder it has another meaning and protects nothing.
    pub readonly: bool,
    /// Used by Windows itself.
    pub system: bool,
    /// The item is a folder.
    pub directory: bool,
}

/// Reads the attributes of a file or folder.
pub fn read(path: &Path) -> io::Result<Attributes> {
    let all = read_all(&win32::verbatim(path))?;
    Ok(Attributes {
        archive: all.contains(FILE_ATTRIBUTE_ARCHIVE),
        hidden: all.contains(FILE_ATTRIBUTE_HIDDEN),
        readonly: all.contains(FILE_ATTRIBUTE_READONLY),
        system: all.contains(FILE_ATTRIBUTE_SYSTEM),
        directory: all.contains(FILE_ATTRIBUTE_DIRECTORY),
    })
}

/// Changes archive, hidden, readonly and system where `after` differs from `before`.
///
/// Everything else stays as it is now, even if that is no longer what `before` says.
pub fn change(path: &Path, before: Attributes, after: Attributes) -> io::Result<()> {
    let path = win32::verbatim(path);
    let mut all = read_all(&path)?;
    for (flag, before, after) in [
        (FILE_ATTRIBUTE_ARCHIVE, before.archive, after.archive),
        (FILE_ATTRIBUTE_HIDDEN, before.hidden, after.hidden),
        (FILE_ATTRIBUTE_READONLY, before.readonly, after.readonly),
        (FILE_ATTRIBUTE_SYSTEM, before.system, after.system),
    ] {
        if before != after {
            all = if after { all | flag } else { all & !flag };
        }
    }
    // To Windows, no attributes at all means "change nothing".
    if all.0 == 0 {
        all = FILE_ATTRIBUTE_NORMAL;
    }
    // SAFETY: the path ends with a null.
    unsafe { SetFileAttributesW(&HSTRING::from(path.as_path()), all) }.map_err(win32::io_error)
}

/// Every attribute of an item, including those that are not shown. Needs a verbatim path.
fn read_all(path: &Path) -> io::Result<FILE_FLAGS_AND_ATTRIBUTES> {
    fs::symlink_metadata(path).map(|metadata| FILE_FLAGS_AND_ATTRIBUTES(metadata.file_attributes()))
}

#[cfg(test)]
#[path = "tests/attributes_tests.rs"]
mod tests;
