//! The Dates tab: when the selected folder or file was created, modified and accessed.

use std::io;
use std::path::PathBuf;

use filnfol_core::format;
use filnfol_core::times::{self, ItemTimes, TimeKind};
use gpui_kit::component::label::Label;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::date_dialog;
use crate::errors;
use crate::look::{self, Look};
use crate::properties_tab::notice;
use crate::strings::{self, dates};

/// The three dates, in display order.
const KINDS: [TimeKind; 3] = [TimeKind::Created, TimeKind::Modified, TimeKind::Accessed];

/// The Dates tab.
pub struct DatesTab {
    /// The folder or file; `None` when a drive is selected.
    path: Option<PathBuf>,
    /// Its dates, once they are read.
    times: Option<ItemTimes>,
    /// Why reading failed.
    error: Option<SharedString>,
    /// Number of the latest read, to recognize late answers.
    generation: u64,
}

impl DatesTab {
    /// An empty tab that waits for its first selection.
    pub fn new() -> Self {
        Self { path: None, times: None, error: None, generation: 0 }
    }

    /// Shows another folder or file, or reads the same one again.
    pub fn show(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        self.path = path;
        self.times = None;
        self.read(cx);
    }

    /// Reads the dates in the background. Until then the old ones stay.
    pub fn read(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        self.generation += 1;
        cx.notify();
        let Some(path) = self.path.clone() else {
            return;
        };
        let generation = self.generation;
        let times = cx.background_spawn(async move { times::read(&path) });
        cx.spawn(async move |this, cx| {
            let times: io::Result<ItemTimes> = times.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    match times {
                        Ok(times) => this.times = Some(times),
                        Err(error) => this.error = Some(errors::message(&error)),
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The dates with their names, once they are read.
    pub fn rows(&self) -> Option<[(TimeKind, String); 3]> {
        self.times.map(|times| {
            KINDS.map(|kind| {
                let value = times.get(kind).and_then(format::date_time);
                (kind, value.unwrap_or_else(|| dates::NOT_RECORDED.to_owned()))
            })
        })
    }

    /// Opens the dialog that changes one of the dates.
    fn change(&mut self, kind: TimeKind, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some(path), Some(times)) = (self.path.clone(), self.times) {
            date_dialog::open(path, kind, times.get(kind), cx.weak_entity(), window, cx);
        }
    }
}

impl Render for DatesTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        let rows = self.rows().map(|rows| {
            rows.map(|(kind, value)| {
                let name = strings::date_kind(kind);
                let field = div()
                    .flex_1()
                    .min_w_0()
                    .h_7()
                    .line_height(px(27.))
                    .px(px(10.))
                    .bg(look.field)
                    .rounded(look::RADIUS)
                    .shadow(look.pressed())
                    .truncate()
                    .child(Label::new(value).id(name).line_height(px(27.)).selectable(true));
                let button = look
                    .button(("change", kind as usize), dates::OPEN_DIALOG)
                    .accessibility_label(strings::change_date_button(kind))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change(kind, window, cx);
                    }));
                v_flex()
                    .gap_1()
                    .child(div().text_color(look.dim).child(name))
                    .child(h_flex().gap(px(10.)).child(field).child(button))
            })
        });
        div().id("dates").size_full().overflow_y_scroll().child(
            v_flex()
                .py_3()
                .px_4()
                .gap_3()
                .children(rows.into_iter().flatten())
                .children(self.error.clone().map(notice)),
        )
    }
}

#[cfg(test)]
#[path = "tests/dates_tab_tests.rs"]
mod tests;
