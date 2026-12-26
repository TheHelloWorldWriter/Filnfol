//! The About dialog: name, version and copyright.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::link::Link;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, FocusHandle, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, img, px, size,
};

use crate::dialog_window;
use crate::links;
use crate::main_window::APP_ICON;

/// The contents of the dialog.
struct AboutDialog {
    /// Has the focus at the start, so that the keys work.
    focus: FocusHandle,
}

/// Opens the dialog.
pub fn open(parent: &Window, cx: &mut App) {
    dialog_window::open(
        "About Filnfol".into(),
        size(px(414.), px(218.)),
        parent,
        cx,
        |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            cx.new(|_| AboutDialog { focus })
        },
    );
}

impl Render for AboutDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        dialog_window::frame(&self.focus, |window, _| window.remove_window(), cx)
            .child(
                h_flex()
                    .flex_1()
                    .items_start()
                    .gap_4()
                    .child(img(APP_ICON.clone()).flex_none().size_12())
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .text_sm()
                            .child(
                                div()
                                    .text_base()
                                    .font_semibold()
                                    .child(concat!("Filnfol ", env!("CARGO_PKG_VERSION"))),
                            )
                            .child("Browse a drive and inspect its files and folders.")
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("© 1997-2026 The Hello World Writer"),
                            )
                            .child(
                                Link::new("github").href(links::GITHUB).child("Filnfol on GitHub"),
                            ),
                    ),
            )
            .child(
                h_flex().justify_end().child(
                    Button::new("ok")
                        .primary()
                        .label("OK")
                        .min_w_20()
                        .on_click(|_, window, _| window.remove_window()),
                ),
            )
    }
}
