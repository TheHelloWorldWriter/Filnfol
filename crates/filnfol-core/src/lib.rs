//! Reads and changes drives, folders and files, without any UI.
//!
//! Paths are ordinary absolute paths, such as `C:\Users`. They may be longer than 260 characters
//! and may contain names that end with a dot or a space. Nothing here follows a link for the item
//! itself: the attributes and dates of a junction or symbolic link are those of the link.
//!
//! All functions may block, so call them off the UI thread.

pub mod attributes;
pub mod details;
pub mod drives;
pub mod folder_size;
pub mod format;
pub mod icons;
pub mod listing;
pub mod times;

mod win32;

#[cfg(test)]
#[path = "tests/test_support.rs"]
mod test_support;
