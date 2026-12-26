//! Tests of the `menu_bar` module.

use gpui_kit::MenuItem;

use super::*;

/// The highlight skips separators and goes around at both ends.
#[test]
fn stepping_skips_separators() {
    let item = |name: &'static str| MenuItem::submenu(gpui_kit::Menu::new(name)).owned();
    let items = [item("a"), MenuItem::separator().owned(), item("b")];
    assert_eq!(step(&items, None, 1), Some(0));
    assert_eq!(step(&items, None, -1), Some(2));
    assert_eq!(step(&items, Some(0), 1), Some(2));
    assert_eq!(step(&items, Some(2), 1), Some(0));
    assert_eq!(step(&items, Some(2), -1), Some(0));
    assert_eq!(step(&[], None, 1), None);
}
