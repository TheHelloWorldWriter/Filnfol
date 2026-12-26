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
    /// The number of folders, without the counted folder itself.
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
                    let size_on_disk = item.size_on_disk(&folder);
                    progress.size.fetch_add(item.size, Relaxed);
                    progress.size_on_disk.fetch_add(size_on_disk, Relaxed);
                    progress.files.fetch_add(1, Relaxed);
                    continue;
                }
                Kind::Folder => pending.push(folder.join(&item.name)),
                Kind::FolderLink => {}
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
    /// A junction, a link to a folder or a mounted drive. Not entered.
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
    /// The space the file takes on the disk, given the folder it is in.
    fn size_on_disk(&self, folder: &Path) -> u64 {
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
/// The cluster size is looked up only if needed, and only once per count, because that is slow.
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
mod tests {
    use std::process::Command;

    use tempfile::TempDir;
    use windows::Win32::System::SystemServices::{
        IO_REPARSE_TAG_CLOUD_1, IO_REPARSE_TAG_MOUNT_POINT, IO_REPARSE_TAG_SYMLINK,
    };

    use super::*;
    use crate::test_support::{junction, run};

    /// Counts a folder without cancelling.
    fn totals(folder: &Path) -> FolderTotals {
        count(folder, &CountProgress::default()).unwrap()
    }

    /// Three files of 100,000, 50 and 0 bytes in two nested folders.
    fn sample() -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        let inner = folder.path().join("outer").join("inner");
        fs::create_dir_all(&inner).unwrap();
        fs::write(folder.path().join("large.bin"), [1; 100_000]).unwrap();
        fs::write(folder.path().join("outer").join("small.txt"), [1; 50]).unwrap();
        fs::write(inner.join("empty.txt"), "").unwrap();
        folder
    }

    /// Files and folders at every level are counted, without the folder itself.
    #[test]
    fn nested_folders() {
        let folder = sample();
        let totals = totals(folder.path());
        assert_eq!((totals.size, totals.files, totals.folders), (100_050, 3, 2));
        assert!(totals.size_on_disk > 0);
        assert_eq!((totals.unreadable_folders, totals.online_only_folders), (0, 0));
    }

    /// The size on disk is the sum of what the details of each file say.
    #[test]
    fn size_on_disk_matches_the_details() {
        let folder = sample();
        // Some file systems do not compress, and then the comparison still holds.
        let _ = Command::new("compact").arg("/c").arg(folder.path().join("large.bin")).output();
        let files = ["large.bin", r"outer\small.txt", r"outer\inner\empty.txt"];
        let expected = files
            .iter()
            .map(|file| crate::details::details(&folder.path().join(file)).unwrap())
            .map(|details| details.size_on_disk.unwrap())
            .sum();
        assert_eq!(totals(folder.path()).size_on_disk, expected);
    }

    /// Programs compressed by Windows take space, although their folder says they do not.
    #[test]
    fn compressed_program() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("program.bin");
        fs::write(&file, vec![b'a'; 1_000_000]).unwrap();
        let output = Command::new("compact").args(["/c", "/exe"]).arg(&file).output().unwrap();
        if !output.status.success() {
            return; // Not every file system can do this.
        }
        let totals = totals(folder.path());
        assert_eq!(totals.size, 1_000_000);
        assert!(totals.size_on_disk > 0 && totals.size_on_disk < 1_000_000, "{totals:?}");
    }

    /// More items than fit in the buffer are all counted, once.
    #[test]
    fn large_folder() {
        let folder = tempfile::tempdir().unwrap();
        for index in 0..2_000 {
            fs::write(folder.path().join(format!("a rather long name {index:050}")), "1").unwrap();
        }
        let totals = totals(folder.path());
        assert_eq!((totals.files, totals.size), (2_000, 2_000));
    }

    /// A junction counts as one folder and is not entered, unless it is the folder to count.
    #[test]
    fn junctions() {
        let folder = sample();
        let link = folder.path().join("link");
        junction(&link, &folder.path().join("outer"));
        let all = totals(folder.path());
        assert_eq!((all.size, all.files, all.folders), (100_050, 3, 3));
        let inside = totals(&link);
        assert_eq!((inside.size, inside.files, inside.folders), (50, 2, 1));
    }

    /// Every name of a file with hard links counts.
    #[test]
    fn hard_links() {
        let folder = sample();
        fs::hard_link(folder.path().join("large.bin"), folder.path().join("second.bin")).unwrap();
        let totals = totals(folder.path());
        assert_eq!((totals.size, totals.files), (200_050, 4));
    }

    /// A cancelled count has no result.
    #[test]
    fn cancelled() {
        let folder = sample();
        let progress = CountProgress::default();
        assert!(!progress.is_cancelled());
        progress.cancel();
        assert!(progress.is_cancelled());
        assert_eq!(count(folder.path(), &progress), None);
        assert_eq!(progress.totals(), FolderTotals::default());
    }

    /// A folder that does not exist counts as unreadable.
    #[test]
    fn missing_folder() {
        let expected = FolderTotals { unreadable_folders: 1, ..Default::default() };
        assert_eq!(totals(&std::env::temp_dir().join("filnfol-no-such-item")), expected);
    }

    /// A folder without permission is counted and reported, and the rest is still counted.
    #[test]
    fn unreadable_folder() {
        let folder = sample();
        let locked = folder.path().join("outer").join("inner");
        let everyone = "*S-1-1-0";
        run(Command::new("icacls").arg(&locked).args(["/deny", &format!("{everyone}:(RD)")]));
        let (all, alone) = (totals(folder.path()), totals(&locked));
        run(Command::new("icacls").arg(&locked).args(["/remove:d", everyone]));
        assert_eq!((all.size, all.files, all.folders), (100_050, 2, 2));
        assert_eq!(all.unreadable_folders, 1);
        assert_eq!(alone, FolderTotals { unreadable_folders: 1, ..Default::default() });
    }

    /// Paths over 260 characters and names that end with a dot or a space work.
    #[test]
    fn unusual_paths() {
        let folder = tempfile::tempdir().unwrap();
        let deep = folder.path().join("d".repeat(200)).join("e".repeat(200)).join("dot.");
        fs::create_dir_all(win32::verbatim(&deep)).unwrap();
        fs::write(win32::verbatim(&deep.join("spaced ")), [1; 10]).unwrap();
        let all = totals(folder.path());
        assert_eq!((all.size, all.files, all.folders), (10, 1, 3));
        assert_eq!(all.unreadable_folders, 0);
        assert_eq!(totals(&deep).files, 1);
    }

    /// Reading with the standard library finds the same items, with sizes in whole clusters.
    #[test]
    fn reading_one_by_one() {
        let folder = sample();
        junction(&folder.path().join("link"), &folder.path().join("outer"));
        let path = win32::verbatim(folder.path());
        let cluster_size = OnceCell::new();
        let summary = |items: Items| {
            let mut items: Vec<_> = items
                .map(|item| item.unwrap())
                .map(|item| (item.name.clone(), item.kind, item.size))
                .collect();
            items.sort_by(|a, b| a.0.cmp(&b.0));
            items
        };
        let mut buffer = vec![0; BUFFER_LENGTH];
        let batches = summary(Box::new(BatchReader::open(&path, &mut buffer).unwrap()));
        assert_eq!(summary(read_one_by_one(&path, &cluster_size).unwrap()), batches);
        assert_eq!(batches.len(), 3);

        let large = read_one_by_one(&path, &cluster_size).unwrap().find_map(|item| {
            item.ok().filter(|item| item.name == "large.bin").map(|item| item.allocated)
        });
        assert_eq!(large, Some(100_000_u64.next_multiple_of(win32::cluster_size(&path).unwrap())));
    }

    /// Only links and folders that exist only online are left out.
    #[test]
    fn kinds() {
        let folder = FILE_ATTRIBUTE_DIRECTORY.0;
        let reparse = FILE_ATTRIBUTE_REPARSE_POINT.0;
        assert!(is_link(folder | reparse, IO_REPARSE_TAG_MOUNT_POINT));
        assert!(is_link(folder | reparse, IO_REPARSE_TAG_SYMLINK));
        assert!(!is_link(folder | reparse, IO_REPARSE_TAG_CLOUD_1));
        // Without the attribute, the tag means nothing.
        assert!(!is_link(folder, IO_REPARSE_TAG_SYMLINK));

        assert_eq!(kind(0, false), Kind::File);
        assert_eq!(kind(reparse, true), Kind::File);
        assert_eq!(kind(folder | reparse, false), Kind::Folder);
        assert_eq!(kind(folder | reparse, true), Kind::FolderLink);
        let online_only = folder | FILE_ATTRIBUTE_RECALL_ON_OPEN.0;
        assert_eq!(kind(online_only, false), Kind::OnlineOnlyFolder);
    }
}
