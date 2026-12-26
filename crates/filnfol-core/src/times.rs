//! The dates of files and folders, and their conversion to local time.

use std::error::Error;
use std::fmt;
use std::fs::{self, FileTimes, Metadata};
use std::io;
use std::os::windows::fs::{FileTimesExt, MetadataExt};
use std::path::Path;
use std::time::SystemTime;

use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, TimeZone};

use crate::win32;

/// Which of the three dates of an item is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeKind {
    /// When the item was created on this drive.
    Created,
    /// When its contents were last changed.
    Modified,
    /// When it was last opened, as far as Windows keeps track of that.
    Accessed,
}

/// The dates of an item. `None` means that the file system stores no such date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemTimes {
    /// When the item was created on this drive.
    pub created: Option<SystemTime>,
    /// When its contents were last changed.
    pub modified: Option<SystemTime>,
    /// When it was last opened, as far as Windows keeps track of that.
    pub accessed: Option<SystemTime>,
}

impl ItemTimes {
    /// The date of the given kind.
    pub fn get(&self, kind: TimeKind) -> Option<SystemTime> {
        match kind {
            TimeKind::Created => self.created,
            TimeKind::Modified => self.modified,
            TimeKind::Accessed => self.accessed,
        }
    }
}

impl From<&Metadata> for ItemTimes {
    fn from(metadata: &Metadata) -> Self {
        // Zero means "not stored", but the standard library turns it into the year 1601.
        let stored = |ticks: u64, time: io::Result<SystemTime>| time.ok().filter(|_| ticks != 0);
        Self {
            created: stored(metadata.creation_time(), metadata.created()),
            modified: stored(metadata.last_write_time(), metadata.modified()),
            accessed: stored(metadata.last_access_time(), metadata.accessed()),
        }
    }
}

/// Why a local time cannot be used. The message is fit to show to a user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalTimeError {
    /// The clocks skipped this time when daylight saving time began.
    Skipped,
    /// The date is outside the range that Windows can store.
    OutOfRange,
}

impl fmt::Display for LocalTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Skipped => "This time does not exist, because the clocks skipped it on that day.",
            Self::OutOfRange => "Windows cannot store this date.",
        })
    }
}

impl Error for LocalTimeError {}

/// Reads the dates of a file or folder.
pub fn read(path: &Path) -> io::Result<ItemTimes> {
    fs::symlink_metadata(win32::verbatim(path)).map(|metadata| ItemTimes::from(&metadata))
}

/// Sets one date and leaves the others alone. Works for folders and read-only files.
pub fn write(path: &Path, kind: TimeKind, time: SystemTime) -> io::Result<()> {
    let times = FileTimes::new();
    let times = match kind {
        TimeKind::Created => times.set_created(time),
        TimeKind::Modified => times.set_modified(time),
        TimeKind::Accessed => times.set_accessed(time),
    };
    fs::set_times_nofollow(win32::verbatim(path), times)
}

/// The time as shown on this PC's clock, using the daylight saving rules of that date.
///
/// `None` when the date is outside the range of [`DateTime`].
pub fn to_local(time: SystemTime) -> Option<DateTime> {
    to_local_in(&TimeZone::system(), time)
}

/// The reverse of [`to_local`]. A time that the clocks skipped is an error; one that happened
/// twice gives the first.
pub fn from_local(time: DateTime) -> Result<SystemTime, LocalTimeError> {
    from_local_in(&TimeZone::system(), time)
}

/// [`to_local`] for any time zone.
fn to_local_in(zone: &TimeZone, time: SystemTime) -> Option<DateTime> {
    Timestamp::try_from(time).ok().map(|time| zone.to_datetime(time))
}

/// [`from_local`] for any time zone.
fn from_local_in(zone: &TimeZone, time: DateTime) -> Result<SystemTime, LocalTimeError> {
    let time = zone.to_ambiguous_timestamp(time);
    if let AmbiguousOffset::Gap { .. } = time.offset() {
        return Err(LocalTimeError::Skipped);
    }
    let time = time.earlier().map_err(|_| LocalTimeError::OutOfRange)?;
    SystemTime::try_from(time).map_err(|_| LocalTimeError::OutOfRange)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jiff::civil::date;

    use super::*;

    /// A zone whose clocks go forward on March 10 and back on November 3, 2024, at 2:00 AM.
    fn new_york() -> TimeZone {
        TimeZone::get("America/New_York").unwrap()
    }

    /// The time some seconds after the start of 1970.
    fn seconds(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    /// Each date can be set alone, on a file, a read-only file and a folder.
    #[test]
    fn write_sets_only_one_date() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("file.txt");
        fs::write(&file, "text").unwrap();
        let readonly = folder.path().join("readonly.txt");
        fs::write(&readonly, "text").unwrap();
        let mut permissions = fs::metadata(&readonly).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&readonly, permissions.clone()).unwrap();
        let subfolder = folder.path().join("folder");
        fs::create_dir(&subfolder).unwrap();

        let kinds = [TimeKind::Created, TimeKind::Modified, TimeKind::Accessed];
        for path in [&file, &readonly, &subfolder] {
            for (index, kind) in kinds.into_iter().enumerate() {
                let before = read(path).unwrap();
                let time = seconds(877_597_089 + index as u64) + Duration::from_nanos(123_456_700);
                write(path, kind, time).unwrap();
                let after = read(path).unwrap();
                for other in kinds {
                    let expected = if other == kind { Some(time) } else { before.get(other) };
                    assert_eq!(after.get(other), expected, "{path:?} {kind:?} {other:?}");
                }
            }
        }

        // Otherwise the temporary folder cannot be deleted on every version of Windows.
        #[expect(clippy::permissions_set_readonly_false, reason = "Windows only")]
        permissions.set_readonly(false);
        fs::set_permissions(&readonly, permissions).unwrap();
    }

    /// The dates of a junction are its own, not those of its target.
    #[test]
    fn junction() {
        let folder = tempfile::tempdir().unwrap();
        let (target, link) = (folder.path().join("target"), folder.path().join("link"));
        fs::create_dir(&target).unwrap();
        crate::test_support::junction(&link, &target);
        let before = read(&target).unwrap();
        write(&link, TimeKind::Modified, seconds(877_597_089)).unwrap();
        assert_eq!(read(&link).unwrap().modified, Some(seconds(877_597_089)));
        assert_eq!(read(&target).unwrap().modified, before.modified);
    }

    /// Names that end with a dot reach the right file.
    #[test]
    fn write_to_a_name_with_a_trailing_dot() {
        let folder = tempfile::tempdir().unwrap();
        let (plain, dotted) = (folder.path().join("name"), folder.path().join("name."));
        fs::write(win32::verbatim(&plain), "").unwrap();
        fs::write(win32::verbatim(&dotted), "").unwrap();
        let before = read(&plain).unwrap();
        write(&dotted, TimeKind::Modified, seconds(1_000_000_000)).unwrap();
        assert_eq!(read(&dotted).unwrap().modified, Some(seconds(1_000_000_000)));
        assert_eq!(read(&plain).unwrap(), before);
    }

    /// A missing item is an error, not a set of empty dates.
    #[test]
    fn missing_item() {
        let folder = tempfile::tempdir().unwrap();
        let missing = folder.path().join("missing");
        assert_eq!(read(&missing).unwrap_err().kind(), io::ErrorKind::NotFound);
        let result = write(&missing, TimeKind::Created, seconds(1));
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    /// Winter and summer dates each use their own offset, whatever today's is.
    #[test]
    fn to_local_uses_the_rules_of_the_date() {
        let winter = to_local_in(&new_york(), seconds(1_705_320_000));
        assert_eq!(winter, Some(date(2024, 1, 15).at(7, 0, 0, 0)));
        let summer = to_local_in(&new_york(), seconds(1_721_044_800));
        assert_eq!(summer, Some(date(2024, 7, 15).at(8, 0, 0, 0)));
    }

    /// Ordinary times survive the way there and back, with their fraction.
    #[test]
    fn local_time_round_trip() {
        for zone in [TimeZone::UTC, new_york(), TimeZone::system()] {
            for start in [1_705_320_000, 1_721_044_800, 877_597_089] {
                let time = seconds(start) + Duration::from_nanos(123_456_700);
                let local = to_local_in(&zone, time).unwrap();
                assert_eq!(from_local_in(&zone, local), Ok(time));
            }
        }
    }

    /// A time that the clocks skipped is refused.
    #[test]
    fn skipped_time() {
        let skipped = date(2024, 3, 10).at(2, 30, 0, 0);
        assert_eq!(from_local_in(&new_york(), skipped), Err(LocalTimeError::Skipped));
    }

    /// Of a time that happened twice, the first is taken.
    #[test]
    fn repeated_time() {
        let repeated = date(2024, 11, 3).at(1, 30, 0, 0);
        assert_eq!(from_local_in(&new_york(), repeated), Ok(seconds(1_730_611_800)));
    }

    /// Dates before 1601 cannot be stored by Windows.
    #[test]
    fn dates_out_of_range() {
        let early = date(1600, 1, 1).at(0, 0, 0, 0);
        assert_eq!(from_local_in(&TimeZone::UTC, early), Err(LocalTimeError::OutOfRange));
        let late = DateTime::MAX;
        assert_eq!(from_local_in(&new_york(), late), Err(LocalTimeError::OutOfRange));
    }
}
