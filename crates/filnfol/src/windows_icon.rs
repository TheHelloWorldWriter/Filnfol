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

/// The icon of Files and Folders 1.0, enlarged to `size` screen pixels without smoothing.
pub fn original(size: u32) -> Option<Arc<RenderImage>> {
    let bytes = include_bytes!("../assets/about/files-and-folders-1.ico");
    let icon = image::load_from_memory_with_format(bytes, image::ImageFormat::Ico).ok()?;
    let mut pixels = icon.resize_exact(size, size, image::imageops::Nearest).into_rgba8();
    pixels.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
    image(IconPixels { width: size, height: size, bgra: pixels.into_raw() })
}

/// Turns the pixels of an icon into an image.
fn image(icon: IconPixels) -> Option<Arc<RenderImage>> {
    // The buffer type says RGBA, but the renderer expects the bytes in BGRA order.
    let buffer = image::RgbaImage::from_raw(icon.width, icon.height, icon.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

#[cfg(test)]
#[path = "tests/windows_icon_tests.rs"]
mod tests;
