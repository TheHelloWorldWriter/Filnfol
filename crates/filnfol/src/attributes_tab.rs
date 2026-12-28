//! The Attributes tab: the attributes of the selected folder or file, which can be changed.

use std::path::PathBuf;

use filnfol_core::attributes::{self, Attributes};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::errors;
use crate::look::Look;
use crate::properties_tab::notice;
use crate::strings::{attributes as text, copied};

/// Gives access to one attribute.
type Field = fn(&mut Attributes) -> &mut bool;

/// The attributes that can be changed, in display order.
const CHANGEABLE: [(&str, Field); 4] = [
    (text::ARCHIVE, |attributes| &mut attributes.archive),
    (text::READ_ONLY, |attributes| &mut attributes.readonly),
    (text::HIDDEN, |attributes| &mut attributes.hidden),
    (text::SYSTEM, |attributes| &mut attributes.system),
];

/// The Attributes tab.
pub struct AttributesTab {
    /// The folder or file; `None` when a drive is selected.
    path: Option<PathBuf>,
    /// The attributes it has.
    saved: Option<Attributes>,
    /// The attributes as set in the check boxes.
    edited: Attributes,
    /// Why reading or writing failed.
    error: Option<SharedString>,
    /// Number of the latest read or write, to recognize late answers.
    generation: u64,
    /// Whether changes are being written.
    is_writing: bool,
}

impl AttributesTab {
    /// An empty tab that waits for its first selection.
    pub fn new() -> Self {
        Self {
            path: None,
            saved: None,
            edited: Attributes::default(),
            error: None,
            generation: 0,
            is_writing: false,
        }
    }

    /// Shows another folder or file, or reads the same one again. Drops changes not applied.
    pub fn show(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        // The write reads the attributes again when it is done.
        if self.is_writing && self.path == path {
            return;
        }
        self.path = path.clone();
        self.saved = None;
        self.edited = Attributes::default();
        self.error = None;
        self.is_writing = false;
        self.generation += 1;
        if let Some(path) = path {
            self.run(move || attributes::read(&path), cx);
        }
        cx.notify();
    }

    /// The names of the attributes that are set on the folder or file, once they are read.
    ///
    /// Changes that are not applied do not count.
    pub fn summary(&self) -> Option<String> {
        let mut saved = self.saved?;
        let mut names: Vec<_> = CHANGEABLE
            .into_iter()
            .filter_map(|(name, field)| field(&mut saved).then_some(name))
            .collect();
        if saved.directory {
            names.push(text::DIRECTORY);
        }
        Some(if names.is_empty() { copied::NO_ATTRIBUTES.to_owned() } else { names.join(", ") })
    }

    /// Whether the check boxes differ from the folder or file.
    fn has_changes(&self) -> bool {
        self.saved.is_some_and(|saved| saved != self.edited)
    }

    /// Writes the changes, then reads the attributes back.
    fn apply(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(saved)) = (self.path.clone(), self.saved) else {
            return;
        };
        if !self.has_changes() || self.is_writing {
            return;
        }
        let edited = self.edited;
        self.is_writing = true;
        self.error = None;
        self.generation += 1;
        self.run(
            move || attributes::change(&path, saved, edited).and_then(|()| attributes::read(&path)),
            cx,
        );
        cx.notify();
    }

    /// Runs `work` in the background and shows the attributes it returns.
    ///
    /// After an error the check boxes stay as they are, so that the user can try again.
    fn run(
        &mut self,
        work: impl FnOnce() -> std::io::Result<Attributes> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let generation = self.generation;
        let result = cx.background_spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let result = result.await;
            this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.is_writing = false;
                match result {
                    Ok(attributes) => {
                        this.saved = Some(attributes);
                        this.edited = attributes;
                    }
                    Err(error) => this.error = Some(errors::message(&error)),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AttributesTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        let is_disabled = self.saved.is_none() || self.is_writing;
        let boxes = CHANGEABLE.map(|(name, field)| {
            let is_checked = *field(&mut self.edited);
            look.checkbox(name, is_checked, is_disabled).w(px(150.)).on_change({
                let this = cx.weak_entity();
                move |_, _, _, cx| {
                    this.update(cx, |this, cx| {
                        *field(&mut this.edited) = !is_checked;
                        cx.notify();
                    })
                    .ok();
                }
            })
        });
        let directory = look.checkbox(text::DIRECTORY, self.edited.directory, true);

        div().id("attributes").size_full().overflow_y_scroll().child(
            v_flex()
                .min_h_full()
                .py_3()
                .px_4()
                .gap_3()
                .child(h_flex().flex_wrap().w(px(300.)).gap_y_3().children(boxes).child(directory))
                .children(self.error.clone().map(notice))
                .child(div().flex_1())
                .child(
                    h_flex().justify_end().child(
                        look.button("apply", text::APPLY)
                            .disabled(!self.has_changes() || self.is_writing)
                            .on_click(cx.listener(|this, _, _, cx| this.apply(cx))),
                    ),
                ),
        )
    }
}

#[cfg(test)]
#[path = "tests/attributes_tab_tests.rs"]
mod tests;
