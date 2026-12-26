//! Type, sizes and short name of one file or folder.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{
    CheckNameLegalDOS8Dot3W, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
};
use windows::Win32::UI::Shell::{
    SHFILEINFOW, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
};
use windows::core::{BOOL, HSTRING};

use crate::win32::{self, Com};

/// What there is to know about a file or folder without counting its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDetails {
    /// Whether the item is a folder, a junction or a link to a folder.
    pub is_folder: bool,
    /// The type as Explorer names it, in the language of Windows.
    pub type_name: String,
    /// The size in bytes, or `None` for folders.
    pub size: Option<u64>,
    /// The space the item takes on the disk in bytes, or `None` for folders.
    pub size_on_disk: Option<u64>,
    /// The 8.3 name, or `None` when the item has none.
    pub short_name: Option<String>,
}

/// Reads the details of a file or folder.
pub fn details(path: &Path) -> io::Result<ItemDetails> {
    let exact_path = win32::verbatim(path);
    let metadata = fs::symlink_metadata(&exact_path)?;
    let is_folder = win32::is_folder(&metadata);
    let size = (!is_folder).then(|| metadata.file_size());
    Ok(ItemDetails {
        is_folder,
        type_name: type_name(path, is_folder),
        size,
        size_on_disk: size.map(|size| size_on_disk(&exact_path, size)),
        short_name: short_name(&exact_path),
    })
}

/// The type as Explorer names it. It comes from the name alone, without touching the disk.
fn type_name(path: &Path, is_folder: bool) -> String {
    let _com = Com::new();
    let attributes = if is_folder { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    // The function refuses long paths, and the name is all it needs. A drive has no name.
    let name = path.file_name().unwrap_or(path.as_os_str());
    let mut info = SHFILEINFOW::default();
    // SAFETY: the name ends with a null, and `info` is passed with its size.
    unsafe {
        SHGetFileInfoW(
            &HSTRING::from(name),
            attributes,
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES,
        );
    }
    // Copied out first, because the structure is packed on some systems.
    let type_name = info.szTypeName;
    win32::text(&type_name)
}

/// The space a file takes on the disk. Needs a verbatim path.
fn size_on_disk(path: &Path, size: u64) -> u64 {
    win32::allocation_size(path).unwrap_or_else(|_| {
        // A few files, such as the page file, cannot be opened even for this.
        let cluster_size = path.parent().and_then(win32::cluster_size).unwrap_or(1);
        size.next_multiple_of(cluster_size)
    })
}

/// The 8.3 name of an item, if it has one. Needs a verbatim path.
fn short_name(path: &Path) -> Option<String> {
    let stored = win32::text(&win32::find_data(path).ok()?.cAlternateFileName);
    if !stored.is_empty() {
        return Some(stored);
    }
    let name = path.file_name().filter(|name| is_short_name(name))?;
    Some(name.to_ascii_uppercase().to_string_lossy().into_owned())
}

/// Whether a name is its own 8.3 name, apart from the case.
fn is_short_name(name: &OsStr) -> bool {
    // Windows accepts these characters, but still gives such a file a separate 8.3 name.
    if !name.is_ascii() || name.as_encoded_bytes().contains(&b' ') {
        return false;
    }
    let mut legal = BOOL::default();
    // SAFETY: the name ends with a null, and `legal` outlives the call.
    let result = unsafe { CheckNameLegalDOS8Dot3W(&HSTRING::from(name), None, None, &mut legal) };
    result.is_ok() && legal.as_bool()
}

#[cfg(test)]
#[path = "tests/details_tests.rs"]
mod tests;
