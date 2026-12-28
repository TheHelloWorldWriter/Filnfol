//! Type, sizes and short name of one file or folder.

use std::fs;
use std::io;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows::Win32::UI::Shell::{
    SHFILEINFOW, SHGFI_TYPENAME, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
};
use windows::core::HSTRING;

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
    /// The separate 8.3 name, or `None` when the item has only its own name.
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
    let cluster_size = path.parent().and_then(win32::cluster_size).unwrap_or(1);
    match win32::allocation_size(path) {
        Ok(allocated) => win32::own_space(allocated, cluster_size),
        // A few files, such as the page file, cannot be opened even for this.
        Err(_) => size.next_multiple_of(cluster_size),
    }
}

/// The 8.3 name Windows stored beside the name of an item. Needs a verbatim path.
fn short_name(path: &Path) -> Option<String> {
    let stored = win32::text(&win32::find_data(path).ok()?.cAlternateFileName);
    // Some file systems store one that differs only in case.
    let is_separate =
        !stored.is_empty() && !path.file_name()?.eq_ignore_ascii_case(stored.as_str());
    is_separate.then_some(stored)
}

#[cfg(test)]
#[path = "tests/details_tests.rs"]
mod tests;
