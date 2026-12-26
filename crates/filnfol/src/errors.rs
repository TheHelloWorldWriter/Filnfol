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
mod tests {
    use super::*;

    /// The error code is cut off, and other messages stay whole.
    #[test]
    fn cuts_off_the_code() {
        let error = io::Error::from_raw_os_error(5);
        assert!(error.to_string().contains("os error 5"));
        assert!(!message(&error).contains("os error"));
        assert_eq!(message(&io::Error::other("Plain text")), "Plain text");
    }
}
