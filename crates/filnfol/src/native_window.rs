//! What Windows offers for a window and the UI framework does not.

use gpui_kit::{Context, Window, WindowAppearance};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{COLORREF, HWND};
use windows::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

/// The handle of a window. Windows in tests have none.
fn handle(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as _)),
        _ => None,
    }
}

/// Keeps the window above others, or stops doing so.
pub fn set_always_on_top(window: &Window, on_top: bool) {
    let Some(handle) = handle(window) else {
        return;
    };
    let place = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: the handle belongs to a window that exists as long as it is borrowed.
    // If the call fails, the window just stays where it was.
    unsafe { SetWindowPos(handle, Some(place), 0, 0, 0, 0, flags) }.ok();
}

/// Colors the title bar of the view's window, now and whenever its state changes.
pub fn color_title_bar<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    paint_title_bar(window);
    cx.observe_window_activation(window, |_, window, _| paint_title_bar(window)).detach();
    cx.observe_window_appearance(window, |_, window, _| paint_title_bar(window)).detach();
}

/// Navy with white text for the active window, grey for others.
fn paint_title_bar(window: &Window) {
    let Some(handle) = handle(window) else {
        return;
    };
    let is_dark =
        matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    let (caption, text) = match (window.is_window_active(), is_dark) {
        (true, false) => (0x000080, 0xffffff),
        (true, true) => (0x10135c, 0xffffff),
        (false, false) => (0x7d8185, 0xe9ebed),
        (false, true) => (0x2a2d31, 0x9a9ea2),
    };
    for (attribute, color) in [(DWMWA_CAPTION_COLOR, caption), (DWMWA_TEXT_COLOR, text)] {
        let color = color_ref(color);
        // SAFETY: the handle belongs to a window that exists as long as it is borrowed, and the
        // color is passed with its size. Windows 10 refuses and keeps its own colors.
        unsafe {
            DwmSetWindowAttribute(
                handle,
                attribute,
                (&raw const color).cast(),
                size_of::<COLORREF>() as u32,
            )
        }
        .ok();
    }
}

/// Turns `0xRRGGBB` into the order Windows uses.
fn color_ref(rgb: u32) -> COLORREF {
    COLORREF(rgb.swap_bytes() >> 8)
}

#[cfg(test)]
#[path = "tests/native_window_tests.rs"]
mod tests;
