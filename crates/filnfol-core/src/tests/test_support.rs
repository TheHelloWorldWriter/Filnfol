//! Helpers shared by the tests.

use std::path::Path;
use std::process::Command;

/// Runs a Windows command and checks that it succeeded.
pub fn run(command: &mut Command) {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {output:?}");
}

/// Creates a junction, which needs no special rights.
pub fn junction(link: &Path, target: &Path) {
    run(Command::new("cmd").args(["/c", "mklink", "/J"]).arg(link).arg(target));
}
