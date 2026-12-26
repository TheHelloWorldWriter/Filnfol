//! Dialogs that are real windows: they have a Windows title bar and block the main window.

use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::{
    App, Bounds, Div, Entity, FocusHandle, InteractiveElement as _, KeyBinding, KeyDownEvent,
    Pixels, Render, SharedString, Size, Stateful, Styled as _, TaskExt as _, TitlebarOptions,
    Window, WindowBounds, WindowKind, WindowOptions, actions, px, size,
};
use windows::Win32::Foundation::RECT;
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    USER_DEFAULT_SCREEN_DPI, WS_CAPTION, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU,
};

actions!(
    filnfol,
    [
        /// Closes the dialog without doing anything.
        CloseDialog,
    ]
);

/// Where the shortcuts of dialogs apply.
const KEY_CONTEXT: &str = "DialogWindow";

/// Sets the shortcuts that work in every dialog.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", CloseDialog, Some(KEY_CONTEXT))]);
}

/// Opens a dialog in the middle of `parent`. `contents` is the size inside the borders.
pub fn open<V: Render>(
    title: impl Into<SharedString>,
    contents: Size<Pixels>,
    parent: &Window,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered_at(
            parent.bounds().center(),
            outer_size(contents, parent.scale_factor()),
        ))),
        // Without this the position would be taken as one on the primary monitor.
        display_id: parent.display(cx).map(|display| display.id()),
        titlebar: Some(TitlebarOptions { title: Some(title.into()), ..Default::default() }),
        kind: WindowKind::Dialog,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, build).detach_and_log_err(cx);
}

/// The size of a dialog with its title bar and borders. The UI framework adds these to the size of
/// an ordinary window, but not to that of a dialog.
fn outer_size(contents: Size<Pixels>, scale_factor: f32) -> Size<Pixels> {
    let mut frame = RECT::default();
    // SAFETY: the call only writes to `frame`. If it fails, the dialog is a little too small.
    unsafe {
        AdjustWindowRectExForDpi(
            &mut frame,
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            false,
            WS_EX_DLGMODALFRAME,
            (USER_DEFAULT_SCREEN_DPI as f32 * scale_factor).round() as u32,
        )
    }
    .ok();
    let logical = |pixels: i32| px(pixels as f32 / scale_factor);
    size(
        contents.width + logical(frame.right - frame.left),
        contents.height + logical(frame.bottom - frame.top),
    )
}

/// The frame around the contents of a dialog. Escape closes it. Enter calls `on_accept`, unless
/// the focused control uses the key itself. Nothing works before `focus` or a control inside has
/// the focus.
pub fn frame(
    focus: &FocusHandle,
    on_accept: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> Stateful<Div> {
    v_flex()
        .id("dialog")
        .track_focus(focus)
        .key_context(KEY_CONTEXT)
        .on_action(|_: &CloseDialog, window, _| window.remove_window())
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let key = &event.keystroke;
            let is_enter = key.key == "enter" && !key.modifiers.modified();
            if is_enter && !event.is_held && !window.default_prevented() {
                cx.stop_propagation();
                on_accept(window, cx);
            }
        })
        .size_full()
        .p_4()
        .gap_4()
        .bg(cx.theme().background)
        .text_color(cx.theme().foreground)
}
