//! Filnfol: browse a drive and see the size, attributes and dates of files and folders.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about_dialog;
mod actions;
mod attributes_tab;
mod browser;
mod date_dialog;
mod dates_tab;
mod dialog_window;
mod drive_picker;
mod errors;
mod folder_count;
mod folder_tree;
mod icons;
mod links;
mod look;
mod main_window;
mod menu_bar;
mod native_window;
mod properties_tab;
mod selection;
mod settings;
mod strings;
mod tree_lines;
mod windows_icon;

use std::env;

use filnfol_core::drives;
use gpui_kit::{
    App, AppContext as _, Bounds, DisplayId, Pixels, TaskExt as _, TitlebarOptions, WindowBounds,
    WindowOptions, point, px, size,
};

use crate::main_window::MainWindow;
use crate::settings::Settings;

/// Smallest useful window.
const MIN_WIDTH: f32 = 680.;
/// Smallest useful window.
const MIN_HEIGHT: f32 = 380.;

/// Opens the window.
fn main() {
    drives::disable_system_error_boxes();
    let settings_file = Settings::default_file();
    let settings = settings_file.as_deref().map(Settings::load).unwrap_or_default();

    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        actions::bind_keys(cx);
        browser::bind_keys(cx);
        look::sync(None, cx);

        let (display_id, bounds) = place_window(&settings, cx);
        let options = WindowOptions {
            display_id,
            window_bounds: Some(if settings.is_maximized {
                WindowBounds::Maximized(bounds)
            } else {
                WindowBounds::Windowed(bounds)
            }),
            window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
            titlebar: Some(TitlebarOptions {
                title: Some(strings::APP_NAME.into()),
                ..Default::default()
            }),
            ..Default::default()
        };

        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| MainWindow::new(start_drive(), settings, settings_file, window, cx))
        })
        .detach_and_log_err(cx);
    });
}

/// The monitor and the place of the window: where it was left, or else the center of the main
/// monitor.
fn place_window(settings: &Settings, cx: &App) -> (Option<DisplayId>, Bounds<Pixels>) {
    let window_size =
        size(px(settings.window_width.max(MIN_WIDTH)), px(settings.window_height.max(MIN_HEIGHT)));
    let last_place = settings.window_position.as_ref().and_then(|position| {
        let bounds = Bounds::new(point(px(position.x), px(position.y)), window_size);
        // The user must be able to grab the title bar.
        let title_bar = point(bounds.center().x, bounds.top() + px(16.));
        let display = cx.displays().into_iter().find(|display| {
            display.uuid().is_ok_and(|id| id.to_string() == position.monitor)
                && display.visible_bounds().contains(&title_bar)
        })?;
        Some((Some(display.id()), bounds))
    });
    last_place.unwrap_or_else(|| (None, Bounds::centered(None, window_size, cx)))
}

/// The drive the app is on, or the first drive if it runs from a network path.
fn start_drive() -> char {
    let own_drive = env::current_exe().ok().and_then(|exe| drives::letter_of(&exe));
    own_drive.or_else(|| drives::letters().first().copied()).unwrap_or('C')
}
