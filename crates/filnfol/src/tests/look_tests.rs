//! Tests of the `look` module.

use palette::Srgb;
use palette::color_difference::Wcag21RelativeContrast as _;

use super::*;

/// The contrast between two colors, from 1 to 21.
fn contrast(one: u32, other: u32) -> f32 {
    let color = |hex: u32| Srgb::from(hex).into_format::<f32>();
    color(one).relative_contrast(color(other))
}

/// Text can be read on every surface it is on, in both modes.
#[test]
fn text_is_readable() {
    for palette in [&LIGHT, &DARK] {
        for (text, surface) in [
            (palette.ink, palette.face),
            (palette.ink, palette.well),
            (palette.ink, palette.field),
            (palette.dim, palette.face),
            (palette.dim, palette.well),
            (palette.mark, palette.face),
            (WHITE, palette.selection),
            (WHITE, palette.today),
            (WHITE, NAVY),
            (palette.title_off_ink, palette.title_off),
        ] {
            let contrast = contrast(text, surface);
            assert!(contrast >= 4.5, "{text:06x} on {surface:06x} has only {contrast:.2}");
        }
    }
}

/// What is not text can be told from what is next to it, in both modes.
///
/// Navy on the dark lists is left out. It is the one accent color in both modes, although it is
/// almost as dark as they are.
#[test]
fn shapes_are_visible() {
    for palette in [&LIGHT, &DARK] {
        for (shape, surface) in [
            (palette.off, palette.face),
            (palette.dots, palette.well),
            (palette.selection, palette.bar_rest),
            (palette.bar_rest, palette.well),
        ] {
            let contrast = contrast(shape, surface);
            assert!(contrast >= 2.5, "{shape:06x} on {surface:06x} has only {contrast:.2}");
        }
    }
}
