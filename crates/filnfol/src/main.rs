//! Filnfol: browse a drive and inspect its files and folders.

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
use std::path::{Component, Prefix};

use filnfol_core::drives;
use gpui_kit::{
    AppContext as _, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px, size,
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

        let window_size = size(
            px(settings.window_width.max(MIN_WIDTH)),
            px(settings.window_height.max(MIN_HEIGHT)),
        );
        let mut bounds = WindowBounds::centered(None, window_size, cx);
        if settings.is_maximized {
            bounds = WindowBounds::Maximized(bounds.get_bounds());
        }
        let options = WindowOptions {
            window_bounds: Some(bounds),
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

/// The drive the app is on, or the first drive if it runs from a network path.
fn start_drive() -> char {
    let own_drive = env::current_exe().ok().and_then(|exe| match exe.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(char::from(letter)),
            _ => None,
        },
        _ => None,
    });
    own_drive
        .map(|letter| letter.to_ascii_uppercase())
        .or_else(|| drives::letters().first().copied())
        .unwrap_or('C')
}
