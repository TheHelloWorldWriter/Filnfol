//! Helpers shared by the modules that call Windows.

use std::ffi::OsString;
use std::fs::Metadata;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Foundation::WIN32_ERROR;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, GetDiskFreeSpaceW};
use windows::core::HSTRING;

/// The path with a prefix that makes Windows use it exactly as it is.
///
/// Without it, Windows drops trailing dots and spaces from names, and limits the length of paths.
pub fn verbatim(path: &Path) -> PathBuf {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return path.to_path_buf();
    };
    let (new_prefix, skipped) = match prefix.kind() {
        Prefix::Disk(_) => (r"\\?\", 0),
        Prefix::UNC(..) => (r"\\?\UNC\", r"\\".len()),
        _ => return path.to_path_buf(),
    };
    let rest = path.as_os_str().encode_wide().skip(skipped);
    let wide: Vec<u16> = new_prefix.encode_utf16().chain(rest).collect();
    OsString::from_wide(&wide).into()
}

/// Whether an item is a folder, a junction or a link to a folder.
///
/// The standard library says that links are not folders.
pub fn is_folder(metadata: &Metadata) -> bool {
    metadata.file_attributes() & FILE_ATTRIBUTE_DIRECTORY.0 != 0
}

/// The text in a buffer that Windows filled, up to the first null.
pub fn text(buffer: &[u16]) -> String {
    let length = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..length])
}

/// The same error for the standard library, which only knows the kind of plain Windows codes.
pub fn io_error(error: windows::core::Error) -> io::Error {
    match WIN32_ERROR::from_error(&error) {
        Some(code) => io::Error::from_raw_os_error(code.0.cast_signed()),
        None => error.into(),
    }
}

/// Sectors in a cluster and bytes in a sector. Needs the root of a volume.
pub fn cluster_shape(root: &Path) -> io::Result<(u32, u32)> {
    let (mut sectors_per_cluster, mut bytes_per_sector) = (0, 0);
    // SAFETY: the path ends with a null, and both numbers outlive the call.
    unsafe {
        GetDiskFreeSpaceW(
            &HSTRING::from(root),
            Some(&mut sectors_per_cluster),
            Some(&mut bytes_per_sector),
            None,
            None,
        )
        .map_err(io_error)?;
    }
    Ok((sectors_per_cluster, bytes_per_sector))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drive and network paths get their prefix, and names are left alone.
    #[test]
    fn verbatim_only_adds_a_prefix() {
        let cases = [
            (r"C:\", r"\\?\C:\"),
            (r"C:\a\name. ", r"\\?\C:\a\name. "),
            (r"\\server\share\a", r"\\?\UNC\server\share\a"),
            (r"\\?\C:\a", r"\\?\C:\a"),
        ];
        for (path, expected) in cases {
            assert_eq!(verbatim(Path::new(path)).as_os_str(), expected);
        }
    }
}
