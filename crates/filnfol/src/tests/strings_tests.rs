//! Tests of the `strings` module.

use super::*;

/// Numbers agree with their nouns.
#[test]
fn numbers_use_the_right_plural() {
    assert_eq!(files_and_folders(1, 0), "1 file, 0 folders");
    assert_eq!(files_and_folders(2, 1), "2 files, 1 folder");
}
