//! The Dates tab: when the selected folder or file was created, modified and accessed.

use std::io;
use std::path::PathBuf;

use filnfol_core::format;
use filnfol_core::times::{self, ItemTimes, TimeKind};
use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::{Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, rems,
};

use crate::date_dialog;
use crate::errors;
use crate::properties_tab::notice;

/// The three dates, in display order.
const KINDS: [TimeKind; 3] = [TimeKind::Created, TimeKind::Modified, TimeKind::Accessed];

/// The label of a date.
fn label(kind: TimeKind) -> &'static str {
    match kind {
        TimeKind::Created => "Created",
        TimeKind::Modified => "Modified",
        TimeKind::Accessed => "Accessed",
    }
}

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

    /// The dates that were read.
    #[cfg(test)]
    pub fn times(&self) -> Option<ItemTimes> {
        self.times
    }

    /// Opens the dialog that changes one of the dates.
    fn change(&mut self, kind: TimeKind, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some(path), Some(times)) = (self.path.clone(), self.times) {
            let title = format!("Change {} date", label(kind).to_lowercase());
            date_dialog::open(title, path, kind, times.get(kind), cx.weak_entity(), window, cx);
        }
    }
}

impl Render for DatesTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.times.map(|times| {
            KINDS.map(|kind| {
                let value = times
                    .get(kind)
                    .and_then(format::date_time)
                    .unwrap_or_else(|| "Not recorded".to_owned());
                h_flex()
                    .gap_3()
                    .child(div().flex_none().w(rems(5.)).text_sm().child(label(kind)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Label::new(value).id(label(kind)).selectable(true).text_sm()),
                    )
                    .child(
                        Button::new(("change", kind as usize))
                            .outline()
                            .small()
                            .label("Change…")
                            .accessibility_label(format!("Change {}…", label(kind)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.change(kind, window, cx);
                            })),
                    )
            })
        });
        div().id("dates").size_full().overflow_y_scroll().child(
            v_flex()
                .p_4()
                .gap_3()
                .children(rows.into_iter().flatten())
                .children(self.error.clone().map(|error| notice(error, cx))),
        )
    }
}
