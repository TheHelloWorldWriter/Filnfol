//! The icons drawn for this app.

use std::sync::{Arc, LazyLock};

use gpui_kit::{Image, ImageFormat};

/// An image that is prepared when it is first used.
type Icon = LazyLock<Arc<Image>>;

/// A closed folder in the tree.
pub static FOLDER: Icon = LazyLock::new(|| svg(include_bytes!("../assets/tree/folder.svg")));

/// An open folder in the tree.
pub static OPEN_FOLDER: Icon =
    LazyLock::new(|| svg(include_bytes!("../assets/tree/open-folder.svg")));

/// A file in the tree.
pub static FILE: Icon = LazyLock::new(|| svg(include_bytes!("../assets/tree/file.svg")));

/// Next to a message about something that went wrong.
pub static WARNING: Icon = LazyLock::new(|| svg(include_bytes!("../assets/messages/warning.svg")));

/// An image from the contents of an SVG file.
fn svg(bytes: &[u8]) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()))
}
