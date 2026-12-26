//! Access to the private state of `attributes_tab` for the window tests.

use super::*;

impl AttributesTab {
    /// The attributes that were read.
    pub fn saved(&self) -> Option<Attributes> {
        self.saved
    }
}
