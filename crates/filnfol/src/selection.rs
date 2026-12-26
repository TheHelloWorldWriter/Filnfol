//! What the user is looking at.

use std::path::{Path, PathBuf};

use filnfol_core::drives;

/// The selected drive, folder or file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    /// A drive, by its letter.
    Drive(char),
    /// Something on a drive.
    Item {
        /// Where it is.
        path: PathBuf,
        /// Whether it is a folder rather than a file.
        is_folder: bool,
    },
}

impl Selection {
    /// The full path; the root folder for a drive.
    pub fn path(&self) -> PathBuf {
        match self {
            Self::Drive(letter) => drives::root(*letter),
            Self::Item { path, .. } => path.clone(),
        }
    }

    /// The path of a folder or file, but not of a drive.
    pub fn item_path(&self) -> Option<&Path> {
        match self {
            Self::Drive(_) => None,
            Self::Item { path, .. } => Some(path),
        }
    }

    /// Whether this is a folder below the root.
    pub fn is_folder(&self) -> bool {
        matches!(self, Self::Item { is_folder: true, .. })
    }
}
