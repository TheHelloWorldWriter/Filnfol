//! The dialog that changes one date of a folder or file.

use std::path::PathBuf;
use std::time::SystemTime;

use filnfol_core::format;
use filnfol_core::times::{self, TimeKind};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::calendar::{Calendar, CalendarState, Date};
use gpui_kit::component::label::Label;
use gpui_kit::component::time_field::{HourCycle, TimeField, TimeFieldState, TimePrecision};
use gpui_kit::component::{Disableable as _, h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, WeakEntity, Window, px, size,
};
use jiff::civil::DateTime;

use crate::dates_tab::DatesTab;
use crate::dialog_window;
use crate::errors;
use crate::properties_tab::notice;
use crate::strings::{self, dates};

/// Years offered by the calendar: those that every Windows file system can hold, with some room.
const YEARS: (i32, i32) = (1980, 2108);

/// The contents of the dialog.
struct DateEditor {
    /// Keeps the keys working when no control has the focus.
    focus: FocusHandle,
    /// The folder or file.
    path: PathBuf,
    /// Which of its dates is changed.
    kind: TimeKind,
    /// The date before the change, in whole seconds; `None` if there was none.
    original: Option<DateTime>,
    /// State of the calendar.
    date: Entity<CalendarState>,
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
    path: PathBuf,
    kind: TimeKind,
    current: Option<SystemTime>,
    tab: WeakEntity<DatesTab>,
    window: &mut Window,
    cx: &mut Context<DatesTab>,
) {
    let title = strings::change_date_title(kind).into();
    dialog_window::open(title, size(px(494.), px(410.)), window, cx, move |window, cx| {
        let editor = cx.new(|cx| DateEditor::new(path, kind, current, tab, window, cx));
        let focus = editor.read(cx).time.focus_handle(cx);
        focus.focus(window, cx);
        editor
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
            focus: cx.focus_handle(),
            path,
            kind,
            original: current.and_then(times::to_local).map(whole_seconds),
            date: cx.new(|cx| CalendarState::new(window, cx).year_range(YEARS)),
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

    /// Writes the date and closes the dialog, or says what is wrong.
    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_writing {
            return;
        }
        let value = self.value(cx);
        // The fields hold whole seconds, so writing back the same value would lose the fraction.
        if value.is_some() && value == self.original {
            window.remove_window();
            return;
        }
        let time = match value.map(times::from_local) {
            Some(Ok(time)) => time,
            Some(Err(error)) => {
                self.fail(strings::local_time_error(error).into(), cx);
                return;
            }
            None => {
                self.fail(dates::NO_DATE.into(), cx);
                return;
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
                    Ok(()) => window.remove_window(),
                    Err(error) => this.fail(errors::message(&error), cx),
                }
            })
            .ok();
        })
        .detach();
    }

    /// Shows why the date was not changed.
    fn fail(&mut self, reason: SharedString, cx: &mut Context<Self>) {
        self.error = Some(reason);
        cx.notify();
    }
}

impl Render for DateEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.weak_entity();
        let accept = move |window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| this.apply(window, cx)).ok();
        };
        let on_click = accept.clone();
        dialog_window::frame(&self.focus, accept, cx)
            .child(
                h_flex()
                    .flex_1()
                    .items_start()
                    .gap_4()
                    .child(
                        Calendar::new(&self.date)
                            .first_day_of_week(format::first_day_of_week())
                            .flex_none(),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_3()
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(Label::new(dates::TIME).text_sm())
                                    .child(TimeField::new(&self.time)),
                            )
                            .child(Button::new("now").outline().label(dates::SET_TO_NOW).on_click(
                                cx.listener(|this, _, window, cx| this.fill_in_now(window, cx)),
                            ))
                            .children(self.error.clone().map(|error| notice(error, cx))),
                    ),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("change")
                            .primary()
                            .label(dates::CHANGE)
                            .min_w_20()
                            .disabled(self.is_writing)
                            .on_click(move |_, window, cx| on_click(window, cx)),
                    )
                    .child(
                        Button::new("cancel")
                            .outline()
                            .label(dates::CANCEL)
                            .min_w_20()
                            .on_click(|_, window, _| window.remove_window()),
                    ),
            )
    }
}

/// Cuts off the fraction of a second, which the fields cannot hold.
fn whole_seconds(value: DateTime) -> DateTime {
    value.date().to_datetime(TimePrecision::Second.truncate(value.time()))
}
