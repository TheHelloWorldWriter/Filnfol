//! The About dialog: name, version, history, copyright and links.

use std::sync::Arc;

use gpui_kit::component::link::Link;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, FocusHandle, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, RenderImage, Role, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, img, px, size,
};

use crate::dialog_window;
use crate::links;
use crate::look::Look;
use crate::strings::{self, about};
use crate::windows_icon;

/// Width and height of the icon.
const ICON_SIZE: Pixels = px(64.);

/// The contents of the dialog.
struct AboutDialog {
    /// Has the focus at the start, so that the keys work.
    focus: FocusHandle,
    /// The icon of the app.
    icon: Option<Arc<RenderImage>>,
    /// The icon of Files and Folders 1.0.
    original_icon: Option<Arc<RenderImage>>,
    /// Whether the dialog shows the icon of 1997. A click on the icon changes it.
    shows_original: bool,
}

/// Opens the dialog.
pub fn open(parent: &Window, cx: &mut App) {
    dialog_window::open(
        strings::ABOUT.into(),
        size(px(414.), px(298.)),
        parent,
        cx,
        |window, cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            let icon_size = f32::from(ICON_SIZE * window.scale_factor()).round() as u32;
            let icon = windows_icon::app(icon_size);
            let original_icon = windows_icon::original(icon_size);
            cx.new(|_| AboutDialog { focus, icon, original_icon, shows_original: false })
        },
    );
}

impl Render for AboutDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        let (icon, icon_name) = if self.shows_original {
            (&self.original_icon, about::ORIGINAL_ICON)
        } else {
            (&self.icon, strings::APP_NAME)
        };
        dialog_window::frame(&self.focus, |window, _| window.remove_window(), look)
            .child(
                h_flex()
                    .flex_1()
                    .items_start()
                    .gap_4()
                    .child(
                        div()
                            .id("icon")
                            .flex_none()
                            .size(ICON_SIZE)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.shows_original = !this.shows_original;
                                cx.notify();
                            }))
                            .role(Role::Image)
                            .aria_label(icon_name)
                            .children(icon.clone().map(|icon| img(icon).size(ICON_SIZE)))
                            .test_support(),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .line_height(px(23.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(about::NAME_AND_VERSION),
                            )
                            .child(about::DESCRIPTION)
                            .child(about::HISTORY)
                            .child(
                                v_flex()
                                    .text_color(look.dim)
                                    .child(about::COPYRIGHT)
                                    .child(about::LICENSE),
                            )
                            .child(
                                h_flex()
                                    .gap_4()
                                    .child(
                                        Link::new("website")
                                            .href(links::WEBSITE)
                                            .child(about::WEBSITE),
                                    )
                                    .child(
                                        Link::new("github")
                                            .href(links::GITHUB)
                                            .child(about::GITHUB),
                                    ),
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
