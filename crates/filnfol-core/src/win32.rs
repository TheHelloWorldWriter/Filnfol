//! Helpers shared by the modules that call Windows.

use std::ffi::OsString;
use std::fs::{Metadata, OpenOptions};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Foundation::{HANDLE, WIN32_ERROR};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_READ_ATTRIBUTES, FILE_STANDARD_INFO, FileStandardInfo, FindClose, FindFirstFileW,
    GetDiskFreeSpaceW, GetFileInformationByHandleEx, GetVolumePathNameW, WIN32_FIND_DATAW,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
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

/// What the parent folder says about an item, without opening the item. Needs a verbatim path.
pub fn find_data(path: &Path) -> io::Result<WIN32_FIND_DATAW> {
    let mut data = WIN32_FIND_DATAW::default();
    // SAFETY: the path ends with a null, `data` outlives the call, and the handle is closed once.
    unsafe {
        let handle = FindFirstFileW(&HSTRING::from(path), &mut data).map_err(io_error)?;
        // Nothing can be done about a handle that does not close.
        let _ = FindClose(handle);
    }
    Ok(data)
}

/// The space a file takes on the disk, as the file system reports it. Needs a verbatim path.
pub fn allocation_size(path: &Path) -> io::Result<u64> {
    let file = OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)?;
    let mut info = FILE_STANDARD_INFO::default();
    // SAFETY: the handle is open, and the buffer has the type and size that belong to the class.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileStandardInfo,
            (&raw mut info).cast(),
            size_of::<FILE_STANDARD_INFO>() as u32,
        )
        .map_err(io_error)?;
    }
    Ok(info.AllocationSize.cast_unsigned())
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

/// Bytes in one cluster of the volume that holds a folder, or `None` if Windows cannot tell.
pub fn cluster_size(folder: &Path) -> Option<u64> {
    let folder = HSTRING::from(folder);
    // Room for the null and for a trailing backslash that the folder itself may not have.
    let mut root = vec![0; folder.len() + 2];
    // SAFETY: the path ends with a null, and the buffer is passed with its length.
    unsafe { GetVolumePathNameW(&folder, &mut root) }.ok()?;
    let length = root.iter().position(|&unit| unit == 0)?;
    let root = PathBuf::from(OsString::from_wide(&root[..length]));
    let (sectors_per_cluster, bytes_per_sector) = cluster_shape(&root).ok()?;
    Some(u64::from(sectors_per_cluster) * u64::from(bytes_per_sector)).filter(|&size| size > 0)
}

/// Keeps COM ready on this thread until dropped. Shell functions need it.
pub struct Com {
    /// Whether there is an initialization to undo.
    initialized: bool,
}

impl Com {
    /// Initializes COM on the calling thread.
    pub fn new() -> Self {
        // SAFETY: the call has no requirements, and `drop` balances it when it succeeds.
        let result =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        // It fails on a thread that already uses COM in another mode, where COM works all the same.
        Self { initialized: result.is_ok() }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: balances the successful call in `new`, on the same thread.
            unsafe { CoUninitialize() }
        }
    }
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

    /// Errors keep a kind that callers can test for.
    #[test]
    fn errors_keep_their_kind() {
        let missing = std::env::temp_dir().join("filnfol-no-such-item");
        assert_eq!(find_data(&missing).unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    /// The cluster size is found from any folder of a volume.
    #[test]
    fn cluster_size_of_a_folder() {
        let size = cluster_size(&verbatim(&std::env::temp_dir())).unwrap();
        assert!(size.is_power_of_two() && size >= 512, "{size}");
    }
}
