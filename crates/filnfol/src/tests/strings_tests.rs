//! Tests of the `strings` module.

use super::*;

/// Numbers agree with their nouns.
#[test]
fn numbers_use_the_right_plural() {
    assert_eq!(files_and_folders(1, 0), "1 file, 0 folders");
    assert_eq!(files_and_folders(2, 1), "2 files, 1 folder");
}

/// Shares too small for a number are told in words, and only once.
#[test]
fn small_shares_are_told_in_words() {
    let percent = |text: &str| Some(text.to_owned());
    assert_eq!(share(percent("26%"), percent("57%")), "26% (57% of used space)");
    assert_eq!(share(None, percent("0.02%")), "Less than 0.01% (0.02% of used space)");
    assert_eq!(share(None, None), "Less than 0.01%");
}
