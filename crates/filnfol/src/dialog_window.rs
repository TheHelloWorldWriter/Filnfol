//! What the dialogs share: each is a real window that blocks the main window.

use gpui_kit::component::v_flex;
use gpui_kit::{
    App, Bounds, Div, Entity, FocusHandle, InteractiveElement as _, Pixels, Render, Size,
    Styled as _, TaskExt as _, TitlebarOptions, Window, WindowBounds, WindowKind, WindowOptions,
};

use crate::look::{self, Look};
use crate::native_window;

/// Opens a dialog in the middle of `parent`. `size` includes the title bar.
pub fn open<V: Render>(
    title: String,
    size: Size<Pixels>,
    parent: &Window,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    let bounds = Bounds::centered_at(parent.bounds().center(), size);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // Without this the position would be taken as one on the primary monitor.
        display_id: parent.display(cx).map(|display| display.id()),
        titlebar: Some(TitlebarOptions { title: Some(title.into()), ..Default::default() }),
        kind: WindowKind::Dialog,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    gpui_kit::open_window(options, cx, move |window, cx| {
        let view = build(window, cx);
        view.update(cx, |_, cx| native_window::color_title_bar(window, cx));
        view
    })
    .detach_and_log_err(cx);
}

/// The outer element of a dialog. Escape closes it. Enter calls `on_enter`, unless a button has
/// the focus. The keys work once `focus` or a control inside has the focus.
pub fn frame(
    focus: &FocusHandle,
    on_enter: impl Fn(&mut Window, &mut App) + 'static,
    look: Look,
) -> Div {
    v_flex()
        .track_focus(focus)
        .on_key_down(move |event, window, cx| match event.keystroke.key.as_str() {
            "escape" => window.remove_window(),
            // Buttons handle Enter themselves and say so this way.
            "enter" if !window.default_prevented() => on_enter(window, cx),
            _ => {}
        })
        .size_full()
        .p_4()
        .gap_4()
        .bg(look.face)
        .text_color(look.ink)
        .text_size(look::TEXT_SIZE)
}
