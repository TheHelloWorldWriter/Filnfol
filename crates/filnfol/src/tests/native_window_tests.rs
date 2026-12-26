//! Tests of the `native_window` module.

use super::*;

/// Windows wants blue in the high byte.
#[test]
fn colors_are_reordered() {
    assert_eq!(color_ref(0x123456), COLORREF(0x563412));
}
