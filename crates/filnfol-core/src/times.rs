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
#[path = "tests/times_tests.rs"]
mod tests;
