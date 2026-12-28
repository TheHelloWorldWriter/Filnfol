//! What is remembered between runs.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use filnfol_core::listing::{SortKey, SortOrder};
use serde::{Deserialize, Serialize};

/// Name of the settings file, the same in both editions.
const FILE_NAME: &str = "Filnfol.settings.json";
/// The folder of the publisher in the user's profile.
const PUBLISHER_FOLDER: &str = "The Hello World Writer";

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

/// The place of the window when it is not maximized.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPosition {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The monitor, because monitors with different scaling can share coordinates.
    pub monitor: String,
}

/// The user's choices, and where the window was left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Width of the window when it is not maximized.
    pub window_width: f32,
    /// Height of the window when it is not maximized.
    pub window_height: f32,
    /// Where the window is; `None` until it is known.
    pub window_position: Option<WindowPosition>,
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
            window_width: 832.,
            window_height: 536.,
            window_position: None,
            is_maximized: false,
            panel_width: 286.,
            sort_by: SortKey::Name,
            sort_descending: false,
            show_icon: true,
            calculate_folder_sizes: true,
            always_on_top: false,
        }
    }
}

impl Settings {
    /// The settings file of this copy of the app.
    pub fn default_file() -> Option<PathBuf> {
        let exe = env::current_exe().ok();
        let local_app_data = env::var_os("LOCALAPPDATA").map(PathBuf::from);
        Self::choose_file(exe.as_deref().and_then(Path::parent), local_app_data.as_deref())
    }

    /// A file beside the exe marks the portable edition. Otherwise the file is in the user's
    /// profile.
    fn choose_file(exe_folder: Option<&Path>, local_app_data: Option<&Path>) -> Option<PathBuf> {
        let portable =
            exe_folder.map(|folder| folder.join(FILE_NAME)).filter(|file| file.is_file());
        portable.or_else(|| {
            Some(local_app_data?.join(PUBLISHER_FOLDER).join("Filnfol").join(FILE_NAME))
        })
    }

    /// Reads the settings. A missing or damaged file gives the defaults.
    pub fn load(file: &Path) -> Self {
        fs::read(file).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
    }

    /// Writes the settings, creating the folder if needed. The old file stays whole until the new
    /// one is complete.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = file.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        fs::rename(&temporary, file)
    }

    /// The order of the tree.
    pub fn sort_order(&self) -> SortOrder {
        SortOrder { key: self.sort_by, descending: self.sort_descending }
    }
}

#[cfg(test)]
#[path = "tests/settings_tests.rs"]
mod tests;
