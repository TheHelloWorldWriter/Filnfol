//! Keeping the window above others, which the UI framework offers only for pop-ups.

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
};

/// Keeps the window above others, or stops doing so.
pub fn set(window: &Window, on_top: bool) {
    // Windows in tests have no handle.
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
        let place = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: the handle belongs to a window that exists as long as it is borrowed.
        // If the call fails, the window just stays where it was.
        unsafe { SetWindowPos(HWND(handle.hwnd.get() as _), Some(place), 0, 0, 0, 0, flags) }.ok();
    }
}
