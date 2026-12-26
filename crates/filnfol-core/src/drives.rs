//! The drives of this PC: letters, kind, label, clusters and space.

use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::NO_ERROR;
use windows::Win32::NetworkManagement::WNet::WNetGetConnectionW;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};
use windows::Win32::System::Diagnostics::Debug::{
    GetErrorMode, SEM_FAILCRITICALERRORS, SetErrorMode, THREAD_ERROR_MODE,
};
use windows::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
};
use windows::core::{HSTRING, PWSTR};

use crate::win32;

/// What a drive is, as Windows reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriveKind {
    /// A hard disk or SSD, which includes most external ones.
    Fixed,
    /// A USB stick, memory card or floppy disk.
    Removable,
    /// A network share with a drive letter.
    Network,
    /// A CD, DVD or Blu-ray drive.
    Optical,
    /// A disk kept in memory.
    RamDisk,
    /// Windows cannot tell, or there is no such drive.
    #[default]
    Unknown,
}

/// What a list of drives shows about one drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveSummary {
    /// The drive letter.
    pub letter: char,
    /// What the drive is.
    pub kind: DriveKind,
    /// The volume label or, for a network drive without one, the path of its share.
    pub label: Option<String>,
}

/// The file system and the space of one drive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriveDetails {
    /// What the drive is.
    pub kind: DriveKind,
    /// The volume label or, for a network drive without one, the path of its share.
    pub label: Option<String>,
    /// The name of the file system, such as `NTFS`.
    pub file_system: String,
    /// Sectors in one cluster.
    pub sectors_per_cluster: u32,
    /// Bytes in one sector.
    pub bytes_per_sector: u32,
    /// All clusters of the drive.
    pub total_clusters: u64,
    /// Clusters not in use.
    pub free_clusters: u64,
}

impl DriveDetails {
    /// Bytes in one cluster.
    pub fn bytes_per_cluster(&self) -> u64 {
        u64::from(self.sectors_per_cluster) * u64::from(self.bytes_per_sector)
    }

    /// The capacity of the drive.
    pub fn total_bytes(&self) -> u64 {
        self.total_clusters * self.bytes_per_cluster()
    }

    /// The free space of the drive.
    pub fn free_bytes(&self) -> u64 {
        self.free_clusters * self.bytes_per_cluster()
    }

    /// The used space of the drive.
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes().saturating_sub(self.free_bytes())
    }
}

/// Stops Windows from showing its own "no disk in the drive" boxes for this process.
pub fn disable_system_error_boxes() {
    // SAFETY: the calls have no requirements.
    unsafe { SetErrorMode(THREAD_ERROR_MODE(GetErrorMode()) | SEM_FAILCRITICALERRORS) };
}

/// Letters of the current drives, without touching the drives.
pub fn letters() -> Vec<char> {
    // SAFETY: the call has no requirements.
    let drives = unsafe { GetLogicalDrives() };
    ('A'..='Z')
        .enumerate()
        .filter(|(bit, _)| drives >> bit & 1 == 1)
        .map(|(_, letter)| letter)
        .collect()
}

/// Root path of a drive, such as `C:\`.
pub fn root(letter: char) -> PathBuf {
    PathBuf::from(format!("{letter}:\\"))
}

/// Kind and label of a drive. Never fails: a drive without a disk has no label.
pub fn summary(letter: char) -> DriveSummary {
    let kind = kind(letter);
    let volume_label = volume(&root(letter)).ok().and_then(|volume| volume.label);
    DriveSummary { letter, kind, label: volume_label.or_else(|| share_label(letter, kind)) }
}

/// File system and space of a drive. Fails when the drive cannot be read.
pub fn details(letter: char) -> io::Result<DriveDetails> {
    let kind = kind(letter);
    let root = root(letter);
    let volume = volume(&root)?;
    let (sectors_per_cluster, bytes_per_sector) = win32::cluster_shape(&root)?;
    let (mut total_bytes, mut free_bytes) = (0, 0);
    // Both numbers respect the quota of the user, if there is one.
    // SAFETY: the path ends with a null, and both numbers outlive the call.
    unsafe {
        GetDiskFreeSpaceExW(
            &HSTRING::from(root.as_path()),
            Some(&mut free_bytes),
            Some(&mut total_bytes),
            None,
        )
        .map_err(win32::io_error)?;
    }
    // `GetDiskFreeSpaceW` counts clusters in 32 bits, too few for the largest drives.
    let bytes_per_cluster = u64::from(sectors_per_cluster) * u64::from(bytes_per_sector);
    let clusters = |bytes: u64| bytes.checked_div(bytes_per_cluster).unwrap_or(0);
    Ok(DriveDetails {
        kind,
        label: volume.label.or_else(|| share_label(letter, kind)),
        file_system: volume.file_system,
        sectors_per_cluster,
        bytes_per_sector,
        total_clusters: clusters(total_bytes),
        free_clusters: clusters(free_bytes),
    })
}

/// What the file system says about itself.
struct Volume {
    /// The volume label, if it has one.
    label: Option<String>,
    /// The name of the file system, such as `NTFS`.
    file_system: String,
}

/// Asks Windows what a drive is.
fn kind(letter: char) -> DriveKind {
    // SAFETY: the path ends with a null.
    match unsafe { GetDriveTypeW(&HSTRING::from(root(letter).as_path())) } {
        DRIVE_FIXED => DriveKind::Fixed,
        DRIVE_REMOVABLE => DriveKind::Removable,
        DRIVE_REMOTE => DriveKind::Network,
        DRIVE_CDROM => DriveKind::Optical,
        DRIVE_RAMDISK => DriveKind::RamDisk,
        _ => DriveKind::Unknown,
    }
}

/// Reads the label and the file system name of a drive.
fn volume(root: &Path) -> io::Result<Volume> {
    // Windows never gives longer names than this.
    let (mut label, mut file_system) = ([0; 261], [0; 261]);
    // SAFETY: the path ends with a null, and the buffers are passed with their lengths.
    unsafe {
        GetVolumeInformationW(
            &HSTRING::from(root),
            Some(&mut label),
            None,
            None,
            None,
            Some(&mut file_system),
        )
        .map_err(win32::io_error)?;
    }
    let label = Some(win32::text(&label)).filter(|label| !label.is_empty());
    Ok(Volume { label, file_system: win32::text(&file_system) })
}

/// The path of the share behind a network drive, such as `\\server\share`.
fn share_label(letter: char, kind: DriveKind) -> Option<String> {
    if kind != DriveKind::Network {
        return None;
    }
    let mut share = [0; 1024];
    let mut length = share.len() as u32;
    // SAFETY: the name ends with a null, and the buffer is passed with its length.
    let result = unsafe {
        WNetGetConnectionW(
            &HSTRING::from(format!("{letter}:")),
            Some(PWSTR(share.as_mut_ptr())),
            &mut length,
        )
    };
    (result == NO_ERROR).then(|| win32::text(&share))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The letter of the drive that holds Windows.
    fn system_drive() -> char {
        std::env::var("SystemDrive").unwrap().chars().next().unwrap().to_ascii_uppercase()
    }

    /// The drive that holds Windows is listed, once.
    #[test]
    fn letters_include_the_system_drive() {
        let letters = letters();
        assert_eq!(letters.iter().filter(|&&letter| letter == system_drive()).count(), 1);
        assert!(letters.is_sorted());
    }

    /// Roots end with a backslash, or they would mean the current folder of the drive.
    #[test]
    fn root_is_a_full_path() {
        assert_eq!(root('C').as_os_str(), r"C:\");
        assert!(root('C').is_absolute());
    }

    /// The numbers of the system drive fit together.
    #[test]
    fn details_of_the_system_drive() {
        let details = details(system_drive()).unwrap();
        assert_eq!(details.kind, DriveKind::Fixed);
        assert_eq!(details.label, summary(system_drive()).label);
        assert!(!details.file_system.is_empty());
        assert!(details.bytes_per_cluster().is_power_of_two());
        assert!(details.free_bytes() > 0 && details.free_bytes() < details.total_bytes());
        assert_eq!(details.used_bytes() + details.free_bytes(), details.total_bytes());
    }

    /// Totals do not overflow 32 bits.
    #[test]
    fn totals_of_a_large_drive() {
        let details = DriveDetails {
            kind: DriveKind::Fixed,
            label: None,
            file_system: "NTFS".into(),
            sectors_per_cluster: 8,
            bytes_per_sector: 512,
            total_clusters: 6_000_000_000,
            free_clusters: 5_000_000_000,
        };
        assert_eq!(details.total_bytes(), 24_576_000_000_000);
        assert_eq!(details.used_bytes(), 4_096_000_000_000);
    }

    /// A letter without a drive has a summary but no details.
    #[test]
    fn missing_drive() {
        let used = letters();
        let Some(letter) = ('A'..='Z').find(|letter| !used.contains(letter)) else { return };
        let expected = DriveSummary { letter, kind: DriveKind::Unknown, label: None };
        assert_eq!(summary(letter), expected);
        assert!(details(letter).is_err());
    }

    /// The error mode is added to what was set before.
    #[test]
    fn error_boxes_are_disabled() {
        disable_system_error_boxes();
        // SAFETY: the call has no requirements.
        let mode = unsafe { GetErrorMode() };
        assert_eq!(mode & SEM_FAILCRITICALERRORS.0, SEM_FAILCRITICALERRORS.0);
    }
}
