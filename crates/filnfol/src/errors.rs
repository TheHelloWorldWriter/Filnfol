//! Error messages for the user.

use std::io;

use gpui_kit::SharedString;

/// The message Windows gives for an error, without the error code Rust adds to it.
pub fn message(error: &io::Error) -> SharedString {
    let text = error.to_string();
    let end = text.rfind(" (os error").unwrap_or(text.len());
    text[..end].to_owned().into()
}

#[cfg(test)]
#[path = "tests/errors_tests.rs"]
mod tests;
