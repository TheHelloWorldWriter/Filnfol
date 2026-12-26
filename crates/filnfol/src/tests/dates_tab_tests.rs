//! Access to the private state of `dates_tab` for the window tests.

use super::*;

impl DatesTab {
    /// The dates that were read.
    pub fn times(&self) -> Option<ItemTimes> {
        self.times
    }
}
