//! Tests of the `icons` module.

use std::path::PathBuf;

use super::*;

/// The folder of Windows.
fn windows_folder() -> PathBuf {
    std::env::var_os("SystemRoot").unwrap().into()
}

/// Checks that an icon has the right amount of data and is not empty.
fn check(icon: &IconPixels) {
    assert_eq!(icon.bgra.len(), icon.width as usize * icon.height as usize * 4);
    let (pixels, _) = icon.bgra.as_chunks::<4>();
    assert!(pixels.iter().any(|pixel| pixel[3] == 255), "no solid pixel");
    assert!(pixels.iter().any(|pixel| pixel[3] == 0), "no clear pixel");
}

/// Files, folders and drives have icons of the requested size.
#[test]
fn ordinary_items() {
    let windows = windows_folder();
    let root = windows.ancestors().last().unwrap();
    for path in [root, &windows, &windows.join("explorer.exe")] {
        for size in [32, 48] {
            let icon = load(path, size).unwrap();
            check(&icon);
            assert_eq!((icon.width, icon.height), (size, size), "{path:?}");
        }
    }
}

/// Items that Windows refuses at first still get an icon.
#[test]
fn refused_items() {
    check(&load(&windows_folder().join(r"Fonts\arial.ttf"), 48).unwrap());

    let folder = tempfile::tempdir().unwrap();
    let deep = folder.path().join("d".repeat(200)).join("e".repeat(200));
    fs::create_dir_all(win32::verbatim(&deep.join("folder."))).unwrap();
    fs::write(win32::verbatim(&deep.join("file.txt")), "text").unwrap();
    check(&load(&deep.join("folder."), 48).unwrap());
    check(&load(&deep.join("file.txt"), 48).unwrap());
}

/// A missing item has no icon.
#[test]
fn missing_item() {
    let missing = std::env::temp_dir().join("filnfol-no-such-item.txt");
    assert_eq!(load(&missing, 48).unwrap_err().kind(), io::ErrorKind::NotFound);
}

/// Straight alpha stays as it is.
#[test]
fn straight_alpha() {
    let mut bgra = [200, 100, 50, 128, 10, 20, 30, 255];
    let expected = bgra;
    straighten_alpha(&mut bgra);
    assert_eq!(bgra, expected);
}

/// Premultiplied colors are divided by their alpha.
#[test]
fn premultiplied_alpha() {
    let mut bgra = [128, 64, 0, 128, 0, 0, 0, 0, 10, 20, 30, 255];
    straighten_alpha(&mut bgra);
    assert_eq!(bgra, [255, 127, 0, 128, 0, 0, 0, 0, 10, 20, 30, 255]);
}

/// An alpha that is zero everywhere means an opaque bitmap.
#[test]
fn unused_alpha() {
    let mut bgra = [1, 2, 3, 0, 4, 5, 6, 0];
    straighten_alpha(&mut bgra);
    assert_eq!(bgra, [1, 2, 3, 255, 4, 5, 6, 255]);
}
