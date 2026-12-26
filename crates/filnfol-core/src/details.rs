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
mod tests {
    use std::fs::File;
    use std::io::{Seek, SeekFrom, Write};
    use std::process::Command;

    use windows::Win32::Storage::FileSystem::GetCompressedFileSizeW;

    use super::*;
    use crate::test_support::run;

    /// The size on disk of a compressed or sparse file, according to a second function.
    fn compressed_size(path: &Path) -> u64 {
        let mut high = 0;
        // SAFETY: the path ends with a null, and `high` outlives the call.
        let low = unsafe { GetCompressedFileSizeW(&HSTRING::from(path), Some(&mut high)) };
        u64::from(high) << 32 | u64::from(low)
    }

    /// An ordinary file takes whole clusters.
    #[test]
    fn ordinary_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("file.txt");
        fs::write(&path, [1; 100_000]).unwrap();
        let details = details(&path).unwrap();
        assert!(!details.is_folder);
        assert!(!details.type_name.is_empty());
        assert_eq!(details.size, Some(100_000));
        let cluster_size = win32::cluster_size(folder.path()).unwrap();
        assert_eq!(details.size_on_disk, Some(100_000_u64.next_multiple_of(cluster_size)));
        assert_eq!(details.short_name.as_deref(), Some("FILE.TXT"));
    }

    /// A compressed file takes less space than its size.
    #[test]
    fn compressed_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("compressed.bin");
        fs::write(&path, vec![b'a'; 1_000_000]).unwrap();
        let output = Command::new("compact").arg("/c").arg(&path).output().unwrap();
        if !output.status.success() {
            return; // The file system of the temporary folder does not compress.
        }
        let details = details(&path).unwrap();
        assert_eq!(details.size, Some(1_000_000));
        assert_eq!(details.size_on_disk, Some(compressed_size(&path)));
        assert!(details.size_on_disk < Some(1_000_000));
    }

    /// The empty part of a sparse file takes no space.
    #[test]
    fn sparse_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("sparse.bin");
        File::create(&path).unwrap();
        run(Command::new("fsutil").args(["sparse", "setflag"]).arg(&path));
        let mut file = File::options().write(true).open(&path).unwrap();
        file.seek(SeekFrom::Start(50_000_000)).unwrap();
        file.write_all(&[1; 1000]).unwrap();
        drop(file);
        let details = details(&path).unwrap();
        assert_eq!(details.size, Some(50_001_000));
        assert_eq!(details.size_on_disk, Some(compressed_size(&path)));
        assert!(details.size_on_disk < Some(1_000_000));
    }

    /// A folder has no sizes, and a dot in its name does not make it a file type.
    #[test]
    fn folder_with_a_dot() {
        let folder = tempfile::tempdir().unwrap();
        let (plain, dotted) = (folder.path().join("plain"), folder.path().join("a.txt"));
        fs::create_dir(&plain).unwrap();
        fs::create_dir(&dotted).unwrap();
        let details = details(&dotted).unwrap();
        assert!(details.is_folder);
        assert_eq!((details.size, details.size_on_disk), (None, None));
        assert_eq!(details.type_name, type_name(&plain, true));
        assert_ne!(details.type_name, type_name(&dotted, false));
    }

    /// The details of a junction are its own, not those of its target.
    #[test]
    fn junction() {
        let folder = tempfile::tempdir().unwrap();
        let link = folder.path().join("link");
        crate::test_support::junction(&link, folder.path());
        assert!(details(&link).unwrap().is_folder);
    }

    /// Paths over 260 characters and names that end with a dot work.
    #[test]
    fn unusual_paths() {
        let folder = tempfile::tempdir().unwrap();
        let deep = folder.path().join("d".repeat(200)).join("e".repeat(200));
        fs::create_dir_all(win32::verbatim(&deep)).unwrap();
        for name in ["file.txt", "dotted."] {
            let path = deep.join(name);
            fs::write(win32::verbatim(&path), [1; 100_000]).unwrap();
            let details = details(&path).unwrap();
            assert_eq!(details.size, Some(100_000));
            assert!(!details.type_name.is_empty());
        }
    }

    /// A name that is not 8.3 gets the name Windows stored for it, or none.
    #[test]
    fn short_name_of_a_long_name() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a longer name.html");
        fs::write(&path, "text").unwrap();
        if let Some(name) = details(&path).unwrap().short_name {
            assert!(name.len() <= 12 && name.ends_with(".HTM"), "{name}");
        }
    }

    /// Only names that Windows would keep as they are count as 8.3 names.
    #[test]
    fn names_that_are_short() {
        for name in ["README", "readme.txt", "12345678.123"] {
            assert!(is_short_name(name.as_ref()), "{name}");
        }
        for name in ["123456789", "a.html", "a.b.c", ".git", "a b.txt", "\u{e9}.txt", "name."] {
            assert!(!is_short_name(name.as_ref()), "{name}");
        }
    }

    /// A missing item is an error.
    #[test]
    fn missing_item() {
        let missing = std::env::temp_dir().join("filnfol-no-such-item");
        assert_eq!(details(&missing).unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
