//! What is remembered between runs.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use filnfol_core::listing::{SortKey, SortOrder};
use serde::{Deserialize, Serialize};

/// Names of the sort keys in the settings file.
#[derive(Serialize, Deserialize)]
#[serde(remote = "SortKey", rename_all = "lowercase")]
enum SortKeyName {
    /// By name.
    Name,
    /// By type, which is the file extension.
    Type,
    /// By date modified.
    Modified,
}

/// The user's choices, and where the window was left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Width of the window when it is not maximized.
    pub window_width: f32,
    /// Height of the window when it is not maximized.
    pub window_height: f32,
    /// Whether the window fills the screen.
    pub is_maximized: bool,
    /// Width of the panel with the tree.
    pub panel_width: f32,
    /// What the tree is sorted by.
    #[serde(with = "SortKeyName")]
    pub sort_by: SortKey,
    /// Whether the tree is sorted in reverse.
    pub sort_descending: bool,
    /// Whether the Properties tab shows the Windows icon.
    pub show_icon: bool,
    /// Whether selecting a folder counts what is in it.
    pub calculate_folder_sizes: bool,
    /// Whether the window stays above others.
    pub always_on_top: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            window_width: 820.,
            window_height: 540.,
            is_maximized: false,
            panel_width: 300.,
            sort_by: SortKey::Name,
            sort_descending: false,
            show_icon: true,
            calculate_folder_sizes: true,
            always_on_top: false,
        }
    }
}

impl Settings {
    /// The settings file of the current Windows user.
    pub fn default_file() -> Option<PathBuf> {
        let folder = env::var_os("LOCALAPPDATA")?;
        Some(Path::new(&folder).join("Filnfol").join("settings.json"))
    }

    /// Reads the settings. A missing or damaged file gives the defaults.
    pub fn load(file: &Path) -> Self {
        fs::read(file).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
    }

    /// Writes the settings, creating the folder if needed.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, serde_json::to_vec_pretty(self)?)
    }

    /// The order of the tree.
    pub fn sort_order(&self) -> SortOrder {
        SortOrder { key: self.sort_by, descending: self.sort_descending }
    }
}

#[cfg(test)]
#[path = "tests/settings_tests.rs"]
mod tests;
