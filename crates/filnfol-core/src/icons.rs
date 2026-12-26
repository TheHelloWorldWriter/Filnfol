//! Icons of files, folders and drives, as plain pixels.

use std::fs;
use std::io;
use std::path::Path;

use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, GetDIBits,
    GetObjectW, HBITMAP,
};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SHFILEINFOW, SHGFI_SYSICONINDEX,
    SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW, SHGetImageList, SHIL_EXTRALARGE, SHIL_LARGE,
    SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};
use windows::core::{HSTRING, Owned};

use crate::win32::{self, Com};

/// Pixels in BGRA order with straight (not premultiplied) alpha, top row first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconPixels {
    /// Pixels in a row.
    pub width: u32,
    /// Number of rows.
    pub height: u32,
    /// Four bytes per pixel, without padding between rows.
    pub bgra: Vec<u8>,
}

/// The icon Explorer shows for a file, folder or drive root, at about `size` pixels.
pub fn load(path: &Path, size: u32) -> io::Result<IconPixels> {
    let _com = Com::new();
    item_icon(path, size).or_else(|_| {
        // Windows refuses some items, such as fonts in their own folder and very long paths.
        let is_folder = win32::is_folder(&fs::symlink_metadata(win32::verbatim(path))?);
        type_icon(path, is_folder, size)
    })
}

/// The icon of one item. Needs COM.
fn item_icon(path: &Path, size: u32) -> io::Result<IconPixels> {
    let size = size.cast_signed();
    // SAFETY: the path ends with a null, and the bitmap is ours to delete.
    let bitmap = unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path), None).map_err(win32::io_error)?;
        let size = SIZE { cx: size, cy: size };
        Owned::new(factory.GetImage(size, SIIGBF_ICONONLY).map_err(win32::io_error)?)
    };
    pixels(*bitmap)
}

/// The icon of all items of the same type, found from the name alone. Needs COM.
fn type_icon(path: &Path, is_folder: bool, size: u32) -> io::Result<IconPixels> {
    let attributes = if is_folder { FILE_ATTRIBUTE_DIRECTORY } else { FILE_ATTRIBUTE_NORMAL };
    let name = path.file_name().unwrap_or(path.as_os_str());
    let list = if size <= 32 { SHIL_LARGE } else { SHIL_EXTRALARGE };
    let mut info = SHFILEINFOW::default();
    let mut parts = ICONINFO::default();
    // SAFETY: the name ends with a null, `info` is passed with its size, and the icon and both of
    // its bitmaps are ours to delete.
    let (color, _mask) = unsafe {
        SHGetFileInfoW(
            &HSTRING::from(name),
            attributes,
            Some(&mut info),
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES,
        );
        let images: IImageList = SHGetImageList(list.cast_signed()).map_err(win32::io_error)?;
        let icon = images.GetIcon(info.iIcon, ILD_TRANSPARENT.0).map_err(win32::io_error)?;
        let icon = Owned::new(icon);
        GetIconInfo(*icon, &mut parts).map_err(win32::io_error)?;
        (Owned::new(parts.hbmColor), Owned::new(parts.hbmMask))
    };
    pixels(*color)
}

/// Copies the pixels out of a bitmap.
fn pixels(bitmap: HBITMAP) -> io::Result<IconPixels> {
    let failed = || io::Error::other("Windows gave no usable icon.");
    let mut shape = BITMAP::default();
    // SAFETY: `shape` is passed with its size.
    let copied = unsafe {
        GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut shape).cast()))
    };
    if copied == 0 || shape.bmWidth <= 0 || shape.bmHeight <= 0 {
        return Err(failed());
    }
    let (width, height) = (shape.bmWidth.unsigned_abs(), shape.bmHeight.unsigned_abs());
    let mut bgra = vec![0; width as usize * height as usize * 4];
    let mut format = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: shape.bmWidth,
            // A negative height asks for the top row first, whatever order the bitmap uses.
            biHeight: -shape.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the buffer holds all rows in the requested format, and the device context is deleted.
    let rows = unsafe {
        let device = CreateCompatibleDC(None);
        let target = Some(bgra.as_mut_ptr().cast());
        let rows = GetDIBits(device, bitmap, 0, height, target, &mut format, DIB_RGB_COLORS);
        // Nothing can be done about a device context that is not deleted.
        let _ = DeleteDC(device);
        rows
    };
    if rows.unsigned_abs() != height {
        return Err(failed());
    }
    straighten_alpha(&mut bgra);
    Ok(IconPixels { width, height, bgra })
}

/// Turns any alpha that Windows uses into straight alpha.
fn straighten_alpha(bgra: &mut [u8]) {
    let (pixels, _) = bgra.as_chunks_mut::<4>();
    if pixels.iter().all(|[.., alpha]| *alpha == 0) {
        // The bitmap has no transparency and leaves the alpha unused.
        pixels.iter_mut().for_each(|[.., alpha]| *alpha = 255);
        return;
    }
    // A premultiplied color is never larger than its alpha. Straight icons have such colors in
    // their soft edges.
    let is_premultiplied =
        pixels.iter().all(|&[blue, green, red, alpha]| blue.max(green).max(red) <= alpha);
    if is_premultiplied {
        for [colors @ .., alpha] in pixels.iter_mut().filter(|[.., alpha]| *alpha > 0) {
            for color in colors {
                *color = (u16::from(*color) * 255 / u16::from(*alpha)) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
}
