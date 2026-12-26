//! Tests of the `attributes` module.

use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NOT_CONTENT_INDEXED;

use super::*;

/// All 16 combinations can be set and read back, on a file and on a folder.
#[test]
fn change_and_read_back() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file.txt");
    fs::write(&file, "text").unwrap();
    let subfolder = folder.path().join("folder");
    fs::create_dir(&subfolder).unwrap();
    for (path, directory) in [(&file, false), (&subfolder, true)] {
        // Counting down ends with no attributes, so that the folder can be deleted.
        for bits in (0..16).rev() {
            let attributes = Attributes {
                archive: bits & 1 != 0,
                hidden: bits & 2 != 0,
                readonly: bits & 4 != 0,
                system: bits & 8 != 0,
                directory,
            };
            change(path, read(path).unwrap(), attributes).unwrap();
            assert_eq!(read(path).unwrap(), attributes);
        }
    }
}

/// Attributes that are not shown survive, and `directory` is ignored.
#[test]
fn change_keeps_other_attributes() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file.txt");
    fs::write(&file, "text").unwrap();
    // SAFETY: the path ends with a null.
    unsafe {
        SetFileAttributesW(&HSTRING::from(file.as_path()), FILE_ATTRIBUTE_NOT_CONTENT_INDEXED)
    }
    .unwrap();
    let before = read_all(&file).unwrap();
    assert!(before.contains(FILE_ATTRIBUTE_NOT_CONTENT_INDEXED));
    let after = Attributes { hidden: true, directory: true, ..Default::default() };
    change(&file, Attributes::default(), after).unwrap();
    assert_eq!(read_all(&file).unwrap(), before | FILE_ATTRIBUTE_HIDDEN);
}

/// Names that end with a dot reach the right file.
#[test]
fn change_a_name_with_a_trailing_dot() {
    let folder = tempfile::tempdir().unwrap();
    let (plain, dotted) = (folder.path().join("name"), folder.path().join("name."));
    fs::write(win32::verbatim(&plain), "").unwrap();
    fs::write(win32::verbatim(&dotted), "").unwrap();
    let after = Attributes { hidden: true, ..Default::default() };
    change(&dotted, Attributes::default(), after).unwrap();
    assert!(read(&dotted).unwrap().hidden);
    assert!(!read(&plain).unwrap().hidden);
}

/// What changed elsewhere since the attributes were read is not undone.
#[test]
fn change_keeps_newer_values() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file.txt");
    fs::write(&file, "text").unwrap();
    let archive = Attributes { archive: true, ..Default::default() };
    change(&file, archive, Attributes::default()).unwrap();
    let before = read(&file).unwrap();
    assert!(!before.archive);
    // Windows sets the attribute when the file is saved.
    fs::write(&file, "new text").unwrap();
    change(&file, before, Attributes { hidden: true, ..before }).unwrap();
    assert_eq!(read(&file).unwrap(), Attributes { archive: true, hidden: true, ..before });
}

/// The attributes of a junction are its own, not those of its target.
#[test]
fn junction() {
    let folder = tempfile::tempdir().unwrap();
    let (target, link) = (folder.path().join("target"), folder.path().join("link"));
    fs::create_dir(&target).unwrap();
    crate::test_support::junction(&link, &target);
    let before = read(&link).unwrap();
    change(&link, before, Attributes { hidden: true, ..before }).unwrap();
    assert!(read(&link).unwrap().hidden);
    assert!(!read(&target).unwrap().hidden);
}

/// A missing item is an error for both functions.
#[test]
fn missing_item() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing");
    assert_eq!(read(&missing).unwrap_err().kind(), io::ErrorKind::NotFound);
    let result = change(&missing, Attributes::default(), Attributes::default());
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
}
