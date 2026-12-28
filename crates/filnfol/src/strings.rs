//! All text the app shows, except messages from Windows and the sizes and dates of
//! `filnfol_core::format`.
//!
//! Text with a number or a name in it is a function, so that whole sentences stay together.

use filnfol_core::drives::DriveKind;
use filnfol_core::format;
use filnfol_core::times::{LocalTimeError, TimeKind};

/// The name of the app.
pub const APP_NAME: &str = "Filnfol";
/// Opens the About dialog, and is its title.
pub const ABOUT: &str = "About Filnfol";

/// The menus.
pub mod menu {
    /// Title of the first menu.
    pub const FILE: &str = "File";
    /// Closes the app.
    pub const EXIT: &str = "Exit";

    /// Title of the menu for copying.
    pub const EDIT: &str = "Edit";
    /// Copies the name of the selection.
    pub const COPY_NAME: &str = "Copy Name";
    /// Copies the full path of the selection.
    pub const COPY_PATH: &str = "Copy Path";
    /// Copies everything known about the selection.
    pub const COPY_DETAILS: &str = "Copy Details";

    /// Title of the menu for what is shown and how.
    pub const VIEW: &str = "View";
    /// Selects the drive itself.
    pub const DRIVE_INFO: &str = "Drive Info";
    /// Reads everything again.
    pub const REFRESH: &str = "Refresh";
    /// Title of the submenu with the sort orders.
    pub const SORT_BY: &str = "Sort By";
    /// Sort order.
    pub const NAME: &str = "Name";
    /// Sort order.
    pub const TYPE: &str = "Type";
    /// Sort order.
    pub const DATE_MODIFIED: &str = "Date Modified";
    /// Sort direction.
    pub const ASCENDING: &str = "Ascending";
    /// Sort direction.
    pub const DESCENDING: &str = "Descending";
    /// Option.
    pub const SHOW_ICON: &str = "Show Icon";
    /// Option.
    pub const COMPUTE_FOLDER_SIZE: &str = "Compute Folder Size";
    /// Option.
    pub const ALWAYS_ON_TOP: &str = "Always on Top";

    /// Title of the last menu.
    pub const HELP: &str = "Help";
    /// Opens the online help.
    pub const HELP_TOPICS: &str = "Help Topics";
    /// Opens the source code of the project.
    pub const SOURCE_CODE: &str = "Source Code on GitHub";
}

/// What the status bar says about a menu, submenu or command while it is highlighted.
pub fn menu_hint(name: &str) -> Option<&'static str> {
    Some(match name {
        menu::FILE => "Contains the Exit command.",
        menu::EXIT => "Exits the program.",

        menu::EDIT => "Contains commands for copying information as text.",
        menu::COPY_NAME => "Copies the name of the selected item.",
        menu::COPY_PATH => "Copies the full path of the selected item.",
        menu::COPY_DETAILS => "Copies all details of the selected item.",

        menu::VIEW => "Contains commands for customizing the main window.",
        menu::DRIVE_INFO => "Shows current drive information.",
        menu::REFRESH => "Reads the drives and the open folders again.",
        menu::SORT_BY => "Contains commands for changing the sort order in the tree.",
        menu::NAME => "Sorts items alphabetically by name.",
        menu::TYPE => "Sorts items by type.",
        menu::DATE_MODIFIED => "Sorts items by the date they were modified.",
        menu::ASCENDING => "Sorts items in ascending order.",
        menu::DESCENDING => "Sorts items in descending order.",
        menu::SHOW_ICON => "Shows the icon of the selected item.",
        menu::COMPUTE_FOLDER_SIZE => "Computes the size of a folder when it is selected.",
        menu::ALWAYS_ON_TOP => "Always keeps this window in the foreground.",

        menu::HELP => "Contains commands for displaying help.",
        menu::HELP_TOPICS => "Opens the help in the browser.",
        menu::SOURCE_CODE => "Opens the source code of the program in the browser.",
        ABOUT => "Displays program information, version and copyright.",
        _ => return None,
    })
}

/// The titles of the tabs.
pub mod tabs {
    /// The first tab.
    pub const PROPERTIES: &str = "Properties";
    /// The second tab.
    pub const ATTRIBUTES: &str = "Attributes";
    /// The third tab.
    pub const DATES: &str = "Dates";
}

/// Names in the copied details, besides those on the tabs.
pub mod copied {
    /// The name of the selection.
    pub const NAME: &str = "Name";
    /// Its full path.
    pub const PATH: &str = "Path";
    /// Its type, or the kind and file system of a drive.
    pub const TYPE: &str = "Type";
    /// The attributes that are set.
    pub const ATTRIBUTES: &str = "Attributes";
    /// Stands for the attributes when none is set.
    pub const NO_ATTRIBUTES: &str = "None";
}

/// The left panel.
pub mod browser {
    /// Read by screen readers for the drive picker.
    pub const DRIVE_PICKER: &str = "Drive";
    /// Shown in a folder that takes long to read.
    pub const LOADING: &str = "Loading…";
    /// Shown in a folder without contents.
    pub const EMPTY: &str = "Empty";
}

/// The Properties tab.
pub mod properties {
    /// Size of the drive.
    pub const CAPACITY: &str = "Capacity";
    /// Also read by screen readers for the bar, and shown below it.
    pub const USED_SPACE: &str = "Used space";
    /// Below the bar: the selected folder.
    pub const THIS_FOLDER: &str = "This folder";
    /// Below the bar: the selected file.
    pub const THIS_FILE: &str = "This file";
    /// Below the bar of a folder or file: what everything else takes.
    pub const OTHER_FILES: &str = "Other files";
    /// How much of the drive a folder or file takes. Also read by screen readers for the bar.
    pub const SHARE_OF_DRIVE: &str = "Share of drive";
    /// Free space of the drive, also shown below the bar.
    pub const FREE_SPACE: &str = "Free space";
    /// Cluster figure of the drive.
    pub const SECTORS_PER_CLUSTER: &str = "Sectors per cluster";
    /// Cluster figure of the drive.
    pub const BYTES_PER_SECTOR: &str = "Bytes per sector";
    /// Cluster figure of the drive.
    pub const BYTES_PER_CLUSTER: &str = "Bytes per cluster";
    /// Cluster figure of the drive.
    pub const TOTAL_CLUSTERS: &str = "Total clusters";
    /// Cluster figure of the drive.
    pub const FREE_CLUSTERS: &str = "Free clusters";

    /// Size of a folder or file.
    pub const SIZE: &str = "Size";
    /// Space a folder or file takes on the drive.
    pub const SIZE_ON_DISK: &str = "Size on disk";
    /// Number of files and folders in a folder.
    pub const CONTAINS: &str = "Contains";
    /// The 8.3 name, shown only when it is separate from the name.
    pub const SHORT_NAME: &str = "MS-DOS name";
    /// Starts the count of one folder.
    pub const COMPUTE_SIZE: &str = "Compute Size";
    /// Shown while the count runs.
    pub const COUNTING: &str = "Counting…";
}

/// The Attributes tab.
pub mod attributes {
    /// Attribute.
    pub const ARCHIVE: &str = "Archive";
    /// Attribute.
    pub const HIDDEN: &str = "Hidden";
    /// Attribute.
    pub const READ_ONLY: &str = "Read-only";
    /// Attribute.
    pub const SYSTEM: &str = "System";
    /// Attribute that cannot be changed.
    pub const DIRECTORY: &str = "Directory";
    /// Writes the changes.
    pub const APPLY: &str = "Apply";
}

/// The Dates tab and the dialog that changes a date.
pub mod dates {
    /// Shown when the file system has no such date.
    pub const NOT_RECORDED: &str = "Not recorded";
    /// Opens the dialog.
    pub const OPEN_DIALOG: &str = "Change…";
    /// Label of the time field.
    pub const TIME: &str = "Time";
    /// Fills in the present date and time.
    pub const SET_TO_NOW: &str = "Set to Now";
    /// Writes the date.
    pub const CHANGE: &str = "Change";
    /// Closes the dialog without a change.
    pub const CANCEL: &str = "Cancel";
    /// Shown when no date is selected in the calendar.
    pub const NO_DATE: &str = "Choose a date.";
}

/// The About dialog.
pub mod about {
    /// Heading.
    pub const NAME_AND_VERSION: &str = concat!("Filnfol ", env!("CARGO_PKG_VERSION"));
    /// Name of the icon of 1997, for screen readers.
    pub const ORIGINAL_ICON: &str = "Files and Folders 1.0";
    /// What the app is for.
    pub const DESCRIPTION: &str =
        "Browse a drive and see the size, attributes and dates of your files and folders.";
    /// Where the app comes from.
    pub const HISTORY: &str =
        "A rewrite of Files and Folders 1.0, a Windows 95 app released on 30 October 1997.";
    /// Copyright notice.
    pub const COPYRIGHT: &str = "© 1997-2026 The Hello World Writer";
    /// The license of the app.
    pub const LICENSE: &str = "Free and open source, under the MIT license";
    /// Opens the page of the app.
    pub const WEBSITE: &str = "Website";
    /// Opens the source code of the project.
    pub const GITHUB: &str = "GitHub";
    /// Closes the dialog.
    pub const OK: &str = "OK";
}

/// The name of a kind of drive.
pub fn drive_kind(kind: DriveKind) -> &'static str {
    match kind {
        DriveKind::Fixed => "Local disk",
        DriveKind::Removable => "Removable drive",
        DriveKind::Network => "Network drive",
        DriveKind::Optical => "Optical drive",
        DriveKind::RamDisk => "RAM disk",
        DriveKind::Unknown => "Drive",
    }
}

/// The label of a date.
pub fn date_kind(kind: TimeKind) -> &'static str {
    match kind {
        TimeKind::Created => "Created",
        TimeKind::Modified => "Modified",
        TimeKind::Accessed => "Accessed",
    }
}

/// The title of the dialog that changes a date.
pub fn change_date_title(kind: TimeKind) -> &'static str {
    match kind {
        TimeKind::Created => "Change Created Date",
        TimeKind::Modified => "Change Modified Date",
        TimeKind::Accessed => "Change Accessed Date",
    }
}

/// Read by screen readers for the button that changes a date.
pub fn change_date_button(kind: TimeKind) -> String {
    format!("Change {}…", date_kind(kind))
}

/// Why a date and time cannot be used.
pub fn local_time_error(error: LocalTimeError) -> &'static str {
    match error {
        LocalTimeError::Skipped => {
            "This time does not exist, because the clocks skipped it on that day."
        }
        LocalTimeError::OutOfRange => "Windows cannot store this date.",
    }
}

/// What a folder or file takes of the drive, such as `0.83% (1.9% of used space)`.
///
/// `None` is a share too small for a number.
pub fn share(of_drive: Option<String>, of_used: Option<String>) -> String {
    let of_drive = of_drive.unwrap_or_else(|| "Less than 0.01%".to_owned());
    match of_used {
        Some(of_used) => format!("{of_drive} ({of_used} of used space)"),
        None => of_drive,
    }
}

/// A line of the copied details, such as `Size: 5 bytes`.
pub fn copied_detail(name: &str, value: &str) -> String {
    format!("{name}: {value}")
}

/// A copied figure of a folder that is still being counted.
pub fn not_final(value: &str) -> String {
    format!("{value}, still counting")
}

/// Counted files and folders, such as `2,092 files, 114 folders`.
pub fn files_and_folders(files: u64, folders: u64) -> String {
    format!("{}, {}", counted(files, "file", "files"), counted_folders(folders))
}

/// Says that some folders are missing from the totals because they could not be opened.
pub fn unreadable_folders(number: u64) -> String {
    format!("Not included: {} that could not be opened.", counted_folders(number))
}

/// Says that some folders are missing from the totals because they exist only online.
pub fn online_only_folders(number: u64) -> String {
    format!("Not included: the contents of {} available only online.", counted_folders(number))
}

/// A number of folders, such as `1 folder`.
fn counted_folders(number: u64) -> String {
    counted(number, "folder", "folders")
}

/// A number with the matching form of its noun.
fn counted(number: u64, one: &str, many: &str) -> String {
    format!("{} {}", format::number(number), if number == 1 { one } else { many })
}

#[cfg(test)]
#[path = "tests/strings_tests.rs"]
mod tests;
