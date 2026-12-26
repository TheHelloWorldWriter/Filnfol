//! A running count of what is in a folder.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use filnfol_core::folder_size::{self, CountProgress, FolderTotals};
use gpui_kit::{AppContext as _, Context};

/// How often the totals on screen are updated.
const UPDATE_INTERVAL: Duration = Duration::from_millis(100);

/// Counts one folder in the background. Dropping it stops the count.
pub struct FolderCount {
    /// Shared with the thread that counts.
    progress: Arc<CountProgress>,
    /// The totals to show.
    totals: FolderTotals,
    /// Whether `totals` is final.
    is_finished: bool,
}

impl FolderCount {
    /// Starts counting.
    pub fn new(folder: PathBuf, cx: &mut Context<Self>) -> Self {
        let progress = Arc::new(CountProgress::default());

        let count = cx.background_spawn({
            let progress = progress.clone();
            async move { folder_size::count(&folder, &progress) }
        });
        cx.spawn(async move |this, cx| {
            if let Some(totals) = count.await {
                this.update(cx, |this, cx| {
                    this.totals = totals;
                    this.is_finished = true;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(UPDATE_INTERVAL).await;
                let is_running = this.update(cx, |this, cx| {
                    if !this.is_finished {
                        this.totals = this.progress.totals();
                        cx.notify();
                    }
                    !this.is_finished
                });
                if !is_running.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();

        Self { progress, totals: FolderTotals::default(), is_finished: false }
    }

    /// The totals so far.
    pub fn totals(&self) -> FolderTotals {
        self.totals
    }

    /// Whether the totals are final.
    pub fn is_finished(&self) -> bool {
        self.is_finished
    }
}

impl Drop for FolderCount {
    fn drop(&mut self) {
        self.progress.cancel();
    }
}

#[cfg(test)]
#[path = "tests/folder_count_tests.rs"]
mod tests;
