//! Tests of the `windows_icon` module.

use super::*;

/// The icon of 1997 is enlarged in whole pixels, with a transparent background.
#[test]
fn the_original_icon_keeps_its_pixels() {
    let icon = original(64).unwrap();
    let pixels = icon.as_bytes(0).unwrap();
    let pixel = |x: usize, y: usize| &pixels[(y * 64 + x) * 4..][..4];
    assert_eq!(pixels.len(), 64 * 64 * 4);
    assert_eq!(pixel(0, 0)[3], 0);
    assert!((0..64 * 64).all(|i| pixel(i % 64, i / 64) == pixel(i % 64 / 2 * 2, i / 64 / 2 * 2)));
}
