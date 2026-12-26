//! The About dialog: name, version and copyright.

use gpui_kit::component::link::Link;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, FocusHandle, FontWeight, IntoElement, ParentElement as _,
    Render, Styled as _, Window, div, img, px, size,
};

use crate::dialog_window;
use crate::icons;
use crate::links;
use crate::look::Look;
use crate::strings::{self, about};

/// The contents of the dialog.
struct AboutDialog {
    /// Has the focus at the start, so that the keys work.
    focus: FocusHandle,
}

/// Opens the dialog.
pub fn open(parent: &Window, cx: &mut App) {
    dialog_window::open(
        strings::ABOUT.into(),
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        dialog_window::frame(&self.focus, |window, _| window.remove_window(), look)
            .child(
                h_flex()
                    .flex_1()
                    .items_start()
                    .gap_4()
                    .child(img(icons::APP.clone()).flex_none().size_12())
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .line_height(px(23.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(about::NAME_AND_VERSION),
                            )
                            .child(about::DESCRIPTION)
                            .child(div().text_color(look.dim).child(about::COPYRIGHT))
                            .child(
                                Link::new("github").href(links::GITHUB).child(strings::ON_GITHUB),
                            ),
                    ),
            )
            .child(
                h_flex().justify_end().child(
                    look.button("ok", about::OK)
                        .min_w_20()
                        .on_click(|_, window, _| window.remove_window()),
                ),
            )
    }
}
