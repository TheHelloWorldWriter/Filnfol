//! Tests of the `details` module.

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
}

/// A file that NTFS keeps inside its file table takes no space of its own.
#[test]
fn tiny_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiny.txt");
    fs::write(&path, [1; 100]).unwrap();
    let allocated = win32::allocation_size(&win32::verbatim(&path)).unwrap();
    if allocated >= win32::cluster_size(folder.path()).unwrap() {
        return; // Other file systems give every file a cluster.
    }
    assert_eq!(details(&path).unwrap().size_on_disk, Some(0));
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

/// A name that is already 8.3 has no separate short name, whatever its case.
#[test]
fn short_name_of_a_short_name() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["README", "file.txt", "ReadMe.md"] {
        let path = folder.path().join(name);
        fs::write(&path, "text").unwrap();
        assert_eq!(details(&path).unwrap().short_name, None, "{name}");
    }
}

/// A missing item is an error.
#[test]
fn missing_item() {
    let missing = std::env::temp_dir().join("filnfol-no-such-item");
    assert_eq!(details(&missing).unwrap_err().kind(), io::ErrorKind::NotFound);
}
