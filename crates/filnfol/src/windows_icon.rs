//! Icons of Windows as images for the window.

use std::path::Path;
use std::sync::Arc;

use filnfol_core::icons::{self, IconPixels};
use gpui_kit::RenderImage;

/// The icon Explorer shows for a file, folder or drive root, at about `size` screen pixels.
///
/// This can take long, so call it in the background.
pub fn load(path: &Path, size: u32) -> Option<Arc<RenderImage>> {
    image(icons::load(path, size).ok()?)
}

/// The icon of the app, at exactly `size` screen pixels.
pub fn app(size: u32) -> Option<Arc<RenderImage>> {
    image(icons::own(size).ok()?)
}

/// Turns the pixels of an icon into an image.
fn image(icon: IconPixels) -> Option<Arc<RenderImage>> {
    // The buffer type says RGBA, but the renderer expects the bytes in BGRA order.
    let buffer = image::RgbaImage::from_raw(icon.width, icon.height, icon.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}
