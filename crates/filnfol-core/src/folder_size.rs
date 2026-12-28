//! Counts everything below a folder, with progress and cancelling.

use std::cell::OnceCell;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use windows::Win32::Foundation::{ERROR_NO_MORE_FILES, HANDLE};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_ID_EXTD_DIR_INFO, FILE_LIST_DIRECTORY, FileIdExtdDirectoryInfo,
    GetFileInformationByHandleEx,
};

use crate::win32;

/// The bit of a reparse tag that marks a link to another place.
const NAME_SURROGATE: u32 = 0x2000_0000;

/// The size of the buffer for listing folders, in units of 8 bytes, as its contents are aligned.
const BUFFER_LENGTH: usize = 64 * 1024 / size_of::<u64>();

/// What a folder contains, in all its subfolders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FolderTotals {
    /// The sizes of all files, in bytes.
    pub size: u64,
    /// The space all files take on the disk, in bytes.
    pub size_on_disk: u64,
    /// The number of files.
    pub files: u64,
    /// The number of folders, without the counted folder itself and without links to folders.
    pub folders: u64,
    /// Folders that could not be opened, or not read to the end.
    pub unreadable_folders: u64,
    /// Folders that exist only online and were not opened.
    pub online_only_folders: u64,
}

/// Totals of a running count, shared with the thread that counts. Use a new one for each count.
#[derive(Debug, Default)]
pub struct CountProgress {
    /// See [`FolderTotals::size`].
    size: AtomicU64,
    /// See [`FolderTotals::size_on_disk`].
    size_on_disk: AtomicU64,
    /// See [`FolderTotals::files`].
    files: AtomicU64,
    /// See [`FolderTotals::folders`].
    folders: AtomicU64,
    /// See [`FolderTotals::unreadable_folders`].
    unreadable_folders: AtomicU64,
    /// See [`FolderTotals::online_only_folders`].
    online_only_folders: AtomicU64,
    /// Set when the count is no longer wanted.
    cancelled: AtomicBool,
}

impl CountProgress {
    /// The totals so far. While the count runs, the numbers may be one item apart.
    pub fn totals(&self) -> FolderTotals {
        FolderTotals {
            size: self.size.load(Relaxed),
            size_on_disk: self.size_on_disk.load(Relaxed),
            files: self.files.load(Relaxed),
            folders: self.folders.load(Relaxed),
            unreadable_folders: self.unreadable_folders.load(Relaxed),
            online_only_folders: self.online_only_folders.load(Relaxed),
        }
    }

    /// Asks the count to stop.
    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    /// Whether the count was asked to stop.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Relaxed)
    }
}

/// Counts everything below `folder`. Returns `None` if cancelled.
pub fn count(folder: &Path, progress: &CountProgress) -> Option<FolderTotals> {
    let folder = win32::verbatim(folder);
    if is_online_only(&folder) {
        progress.online_only_folders.fetch_add(1, Relaxed);
        return Some(progress.totals());
    }
    let mut buffer = vec![0; BUFFER_LENGTH];
    let cluster_size = OnceCell::new();
    let mut pending = vec![folder];
    while let Some(folder) = pending.pop() {
        if progress.is_cancelled() {
            return None;
        }
        let Ok(items) = read(&folder, &mut buffer, &cluster_size) else {
            progress.unreadable_folders.fetch_add(1, Relaxed);
            continue;
        };
        for item in items {
            if progress.is_cancelled() {
                return None;
            }
            let Ok(item) = item else {
                progress.unreadable_folders.fetch_add(1, Relaxed);
                break;
            };
            match item.kind {
                Kind::File => {
                    let cluster_size =
                        *cluster_size.get_or_init(|| win32::cluster_size(&folder).unwrap_or(1));
                    let size_on_disk = win32::own_space(item.allocated(&folder), cluster_size);
                    progress.size.fetch_add(item.size, Relaxed);
                    progress.size_on_disk.fetch_add(size_on_disk, Relaxed);
                    progress.files.fetch_add(1, Relaxed);
                    continue;
                }
                Kind::Folder => pending.push(folder.join(&item.name)),
                Kind::FolderLink => continue,
                Kind::OnlineOnlyFolder => {
                    progress.online_only_folders.fetch_add(1, Relaxed);
                }
            }
            progress.folders.fetch_add(1, Relaxed);
        }
    }
    Some(progress.totals())
}

/// Whether a folder exists only online, found out without opening it.
fn is_online_only(folder: &Path) -> bool {
    // A drive has no parent folder to ask, but it is never online only.
    win32::find_data(folder)
        .is_ok_and(|data| kind(data.dwFileAttributes, false) == Kind::OnlineOnlyFolder)
}

/// What an item of a folder means for the count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A file, or a link to one.
    File,
    /// A folder to enter.
    Folder,
    /// A junction, a link to a folder or a mounted drive. Not counted or entered.
    FolderLink,
    /// A folder that would have to be downloaded. Not entered.
    OnlineOnlyFolder,
}

/// Tells the kind of an item from its attributes and whether it is a link.
fn kind(attributes: u32, is_link: bool) -> Kind {
    let attributes = FILE_FLAGS_AND_ATTRIBUTES(attributes);
    if !attributes.contains(FILE_ATTRIBUTE_DIRECTORY) {
        Kind::File
    } else if is_link {
        Kind::FolderLink
    } else if attributes.contains(FILE_ATTRIBUTE_RECALL_ON_OPEN) {
        Kind::OnlineOnlyFolder
    } else {
        Kind::Folder
    }
}

/// Whether an item with this reparse tag is a link. Other tags mark ordinary items.
fn is_link(attributes: u32, reparse_tag: u32) -> bool {
    FILE_FLAGS_AND_ATTRIBUTES(attributes).contains(FILE_ATTRIBUTE_REPARSE_POINT)
        && reparse_tag & NAME_SURROGATE != 0
}

/// One item of a folder.
struct Item {
    /// The name exactly as it is stored.
    name: OsString,
    /// What the item means for the count.
    kind: Kind,
    /// All attributes.
    attributes: FILE_FLAGS_AND_ATTRIBUTES,
    /// The size in bytes.
    size: u64,
    /// The space it takes on the disk, according to its folder.
    allocated: u64,
}

impl Item {
    /// The space the file system reports for the file, given the folder it is in.
    fn allocated(&self, folder: &Path) -> u64 {
        // For programs that Windows itself compressed, the folder says 0, but the file knows.
        let may_take_none = FILE_ATTRIBUTE_SPARSE_FILE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;
        if self.allocated > 0 || self.size == 0 || (self.attributes & may_take_none).0 != 0 {
            return self.allocated;
        }
        win32::allocation_size(&folder.join(&self.name)).unwrap_or(self.allocated)
    }
}

/// The items of a folder, one by one.
type Items<'a> = Box<dyn Iterator<Item = io::Result<Item>> + 'a>;

/// Reads a folder in the best way its file system supports.
///
/// The cluster size is looked up only once per count, because that is slow.
/// All folders of a count are on the same volume, as links to other volumes are not entered.
fn read<'a>(
    folder: &Path,
    buffer: &'a mut [u64],
    cluster_size: &OnceCell<u64>,
) -> io::Result<Items<'a>> {
    match BatchReader::open(folder, buffer) {
        Ok(reader) => Ok(Box::new(reader)),
        Err(_) => read_one_by_one(folder, cluster_size),
    }
}

/// Reads a folder with the standard library, which does not tell the space on the disk.
fn read_one_by_one(folder: &Path, cluster_size: &OnceCell<u64>) -> io::Result<Items<'static>> {
    let entries = fs::read_dir(folder)?;
    let cluster_size = *cluster_size.get_or_init(|| win32::cluster_size(folder).unwrap_or(1));
    Ok(Box::new(entries.map(move |entry| {
        let entry = entry?;
        let metadata = entry.metadata()?;
        Ok(Item {
            name: entry.file_name(),
            kind: kind(metadata.file_attributes(), metadata.is_symlink()),
            attributes: FILE_FLAGS_AND_ATTRIBUTES(metadata.file_attributes()),
            size: metadata.file_size(),
            allocated: metadata.file_size().next_multiple_of(cluster_size),
        })
    })))
}

/// Reads a folder many items at a time, including the space they take on the disk.
struct BatchReader<'a> {
    /// The open folder.
    folder: File,
    /// Holds the current batch.
    buffer: &'a mut [u64],
    /// Where in the buffer the next item is, in bytes, or `None` when a new batch is needed.
    next: Option<usize>,
}

impl<'a> BatchReader<'a> {
    /// Opens a folder and reads the first batch, which fails if the file system cannot do this.
    fn open(folder: &Path, buffer: &'a mut [u64]) -> io::Result<Self> {
        let folder = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(folder)?;
        let mut reader = Self { folder, buffer, next: None };
        reader.read_batch()?;
        Ok(reader)
    }

    /// Fills the buffer with the next items. Returns false when there are none left.
    fn read_batch(&mut self) -> io::Result<bool> {
        // SAFETY: the handle is open, and the buffer is aligned and passed with its size.
        let result = unsafe {
            GetFileInformationByHandleEx(
                HANDLE(self.folder.as_raw_handle()),
                FileIdExtdDirectoryInfo,
                self.buffer.as_mut_ptr().cast(),
                size_of_val(self.buffer) as u32,
            )
        };
        match result {
            Ok(()) => {
                self.next = Some(0);
                Ok(true)
            }
            Err(error) if error.code() == ERROR_NO_MORE_FILES.to_hresult() => Ok(false),
            Err(error) => Err(win32::io_error(error)),
        }
    }

    /// Takes the item at an offset in the buffer.
    fn take(&mut self, offset: usize) -> Item {
        // SAFETY: Windows filled the buffer with aligned items that each hold the distance to the
        // next one, and `offset` is the start of one. Its fields are read one by one, because the
        // last item may end before the size of the whole structure.
        unsafe {
            let info =
                self.buffer.as_ptr().cast::<u8>().add(offset).cast::<FILE_ID_EXTD_DIR_INFO>();
            let distance = (*info).NextEntryOffset as usize;
            self.next = (distance != 0).then_some(offset + distance);
            let name = slice::from_raw_parts(
                (&raw const (*info).FileName).cast::<u16>(),
                (*info).FileNameLength as usize / size_of::<u16>(),
            );
            let attributes = (*info).FileAttributes;
            Item {
                name: OsString::from_wide(name),
                kind: kind(attributes, is_link(attributes, (*info).ReparsePointTag)),
                attributes: FILE_FLAGS_AND_ATTRIBUTES(attributes),
                size: (*info).EndOfFile.cast_unsigned(),
                allocated: (*info).AllocationSize.cast_unsigned(),
            }
        }
    }
}

impl Iterator for BatchReader<'_> {
    type Item = io::Result<Item>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let offset = match self.next {
                Some(offset) => offset,
                None => match self.read_batch() {
                    Ok(true) => 0,
                    Ok(false) => return None,
                    Err(error) => return Some(Err(error)),
                },
            };
            let item = self.take(offset);
            // Every folder lists itself and its parent, too.
            if item.name != "." && item.name != ".." {
                return Some(Ok(item));
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/folder_size_tests.rs"]
mod tests;
