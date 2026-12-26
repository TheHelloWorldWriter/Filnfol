//! Counts the folders given on the command line, and shows the totals and the time taken.

use std::path::Path;
use std::time::Instant;

use filnfol_core::folder_size::{CountProgress, count};
use filnfol_core::format;

/// Counts each folder in turn.
fn main() {
    for folder in std::env::args_os().skip(1) {
        let start = Instant::now();
        let totals = count(Path::new(&folder), &CountProgress::default()).unwrap_or_default();
        let time = start.elapsed();
        println!("{} in {time:.1?}", Path::new(&folder).display());
        println!("  Size: {}", format::size(totals.size));
        println!("  Size on disk: {}", format::size(totals.size_on_disk));
        println!("  Files: {}", format::number(totals.files));
        println!("  Folders: {}", format::number(totals.folders));
        println!("  Not readable: {}", format::number(totals.unreadable_folders));
        println!("  Online only: {}", format::number(totals.online_only_folders));
    }
}
