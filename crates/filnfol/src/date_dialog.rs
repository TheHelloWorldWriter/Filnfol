//! The dialog that changes one date of a folder or file.

use std::path::PathBuf;
use std::time::SystemTime;

use filnfol_core::format;
use filnfol_core::times::{self, TimeKind};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::calendar::Date;
use gpui_kit::component::date_picker::{DatePicker, DatePickerState};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::time_field::{HourCycle, TimeField, TimeFieldState, TimePrecision};
use gpui_kit::component::{Disableable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, WeakEntity, Window, div,
};
use jiff::civil::DateTime;

use crate::dates_tab::DatesTab;
use crate::errors;
use crate::properties_tab::notice;

/// Years offered by the calendar: those that every Windows file system can hold, with some room.
const YEARS: (i32, i32) = (1980, 2108);

/// The contents of the dialog.
struct DateEditor {
    /// The folder or file.
    path: PathBuf,
    /// Which of its dates is changed.
    kind: TimeKind,
    /// The date before the change, in whole seconds; `None` if there was none.
    original: Option<DateTime>,
    /// State of the date picker.
    date: Entity<DatePickerState>,
    /// State of the time field.
    time: Entity<TimeFieldState>,
    /// Why the date could not be changed.
    error: Option<SharedString>,
    /// Whether the change is being written.
    is_writing: bool,
    /// The tab to update afterwards.
    tab: WeakEntity<DatesTab>,
}

/// Opens the dialog. Starts with `current`, or with the present time if there is none.
pub fn open(
    title: String,
    path: PathBuf,
    kind: TimeKind,
    current: Option<SystemTime>,
    tab: WeakEntity<DatesTab>,
    window: &mut Window,
    cx: &mut Context<DatesTab>,
) {
    let editor = cx.new(|cx| DateEditor::new(path, kind, current, tab, window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let is_writing = editor.read(cx).is_writing;
        let on_ok = editor.clone();
        dialog
            .title(title.clone())
            .child(editor.clone())
            .on_ok(move |_, window, cx| on_ok.update(cx, |editor, cx| editor.apply(window, cx)))
            .footer(
                // The parts fill their parent, so each gets one that is as wide as its button.
                DialogFooter::new()
                    .child(div().child(
                        DialogClose::new().trigger(|button| button.outline().label("Cancel")),
                    ))
                    .child(div().child(DialogAction::new().child(
                        Button::new("change").primary().label("Change").disabled(is_writing),
                    ))),
            )
    });
}

impl DateEditor {
    /// An editor filled with the current date.
    fn new(
        path: PathBuf,
        kind: TimeKind,
        current: Option<SystemTime>,
        tab: WeakEntity<DatesTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hours = if format::uses_24_hour_clock() { HourCycle::H23 } else { HourCycle::H12 };
        let mut this = Self {
            path,
            kind,
            original: current.and_then(times::to_local).map(whole_seconds),
            date: cx.new(|cx| {
                let mut date = DatePickerState::new(window, cx)
                    .date_format(format::short_date_format())
                    .first_day_of_week(format::first_day_of_week());
                date.set_year_range(YEARS, cx);
                date
            }),
            time: cx.new(|cx| {
                TimeFieldState::new(window, cx).precision(TimePrecision::Second).hour_cycle(hours)
            }),
            error: None,
            is_writing: false,
            tab,
        };
        match this.original {
            Some(original) => this.fill_in(original, window, cx),
            None => this.fill_in_now(window, cx),
        }
        this
    }

    /// Fills in date and time.
    fn fill_in(&mut self, value: DateTime, window: &mut Window, cx: &mut Context<Self>) {
        self.date.update(cx, |date, cx| date.set_date(value.date(), window, cx));
        self.time.update(cx, |time, cx| time.set_time(value.time(), window, cx));
        cx.notify();
    }

    /// Fills in the present date and time.
    fn fill_in_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(now) = times::to_local(SystemTime::now()) {
            self.fill_in(whole_seconds(now), window, cx);
        }
    }

    /// The date and time as filled in; `None` if the date is empty.
    fn value(&self, cx: &Context<Self>) -> Option<DateTime> {
        match self.date.read(cx).date() {
            Date::Single(Some(date)) => Some(date.to_datetime(self.time.read(cx).time())),
            _ => None,
        }
    }

    /// Writes the date and closes the dialog, or says what is wrong. Returns whether the dialog
    /// can close at once, which is so when nothing was changed.
    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.is_writing {
            return false;
        }
        let value = self.value(cx);
        // The fields hold whole seconds, so writing back the same value would lose the fraction.
        if value.is_some() && value == self.original {
            return true;
        }
        let time = match value.map(times::from_local) {
            Some(Ok(time)) => time,
            Some(Err(error)) => {
                self.fail(error.to_string().into(), cx);
                return false;
            }
            None => {
                self.fail("Choose a date.".into(), cx);
                return false;
            }
        };

        self.is_writing = true;
        self.error = None;
        cx.notify();
        let (path, kind, tab) = (self.path.clone(), self.kind, self.tab.clone());
        let written = cx.background_spawn(async move { times::write(&path, kind, time) });
        cx.spawn_in(window, async move |this, cx| {
            let written = written.await;
            // The user may have closed the dialog in the meantime, but the date has changed.
            if written.is_ok() {
                tab.update(cx, |tab, cx| tab.read(cx)).ok();
            }
            this.update_in(cx, |this, window, cx| {
                this.is_writing = false;
                match written {
                    Ok(()) => window.close_dialog(cx),
                    Err(error) => this.fail(errors::message(&error), cx),
                }
            })
            .ok();
        })
        .detach();
        false
    }

    /// Shows why the date was not changed.
    fn fail(&mut self, reason: SharedString, cx: &mut Context<Self>) {
        self.error = Some(reason);
        cx.notify();
    }
}

impl Render for DateEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(DatePicker::new(&self.date).accessibility_label("Date")),
                    )
                    .child(TimeField::new(&self.time))
                    .child(Button::new("now").outline().label("Now").on_click(cx.listener(
                        |this, _, window, cx| {
                            this.fill_in_now(window, cx);
                        },
                    ))),
            )
            .children(self.error.clone().map(|error| notice(error, cx)))
    }
}

/// Cuts off the fraction of a second, which the fields cannot hold.
fn whole_seconds(value: DateTime) -> DateTime {
    value.date().to_datetime(TimePrecision::Second.truncate(value.time()))
}
