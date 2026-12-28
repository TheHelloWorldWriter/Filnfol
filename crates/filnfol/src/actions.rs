//! Commands, their shortcuts and the menus.

use filnfol_core::listing::SortKey;
use gpui_kit::{Action, App, KeyBinding, Menu, MenuItem, OwnedMenu, actions};

use crate::settings::Settings;
use crate::strings::{self, menu};

actions!(
    filnfol,
    [
        /// Closes the app.
        Exit,
        /// Copies the name of the selection.
        CopyName,
        /// Copies the full path of the selection.
        CopyPath,
        /// Copies everything known about the selection as text.
        CopyDetails,
        /// Shows the properties of the drive instead of the selected item.
        ShowDrive,
        /// Reads everything shown again.
        Refresh,
        /// Shows or hides the Windows icon on the Properties tab.
        ToggleIcon,
        /// Turns counting of selected folders on or off.
        ToggleFolderSizes,
        /// Keeps the window above others, or stops doing so.
        ToggleAlwaysOnTop,
        /// Opens the online help.
        OpenHelp,
        /// Opens the source code of the project.
        OpenGitHub,
        /// Shows name, version and copyright.
        ShowAbout,
        /// Opens the first menu, or closes the open one.
        ToggleMenuBar,
        /// Opens the Properties tab.
        ShowProperties,
        /// Opens the Attributes tab.
        ShowAttributes,
        /// Opens the Dates tab.
        ShowDates,
    ]
);

/// Sorts the tree by this key.
#[derive(Action, Clone, PartialEq)]
#[action(namespace = filnfol, no_json)]
pub struct SortBy(pub SortKey);

/// Sorts the tree in reverse or in normal order.
#[derive(Action, Clone, PartialEq)]
#[action(namespace = filnfol, no_json)]
pub struct SortDescending(pub bool);

/// Sets the shortcuts that work everywhere in the window.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("alt-f4", Exit, None),
        KeyBinding::new("ctrl-shift-c", CopyPath, None),
        KeyBinding::new("ctrl-d", ShowDrive, None),
        KeyBinding::new("f1", OpenHelp, None),
        KeyBinding::new("f5", Refresh, None),
        KeyBinding::new("f10", ToggleMenuBar, None),
        KeyBinding::new("ctrl-1", ShowProperties, None),
        KeyBinding::new("ctrl-2", ShowAttributes, None),
        KeyBinding::new("ctrl-3", ShowDates, None),
    ]);
}

/// The menus, with check marks that match the settings.
pub fn menus(settings: &Settings) -> Vec<OwnedMenu> {
    let sort_by = |label: &'static str, key: SortKey| {
        MenuItem::action(label, SortBy(key)).checked(settings.sort_by == key)
    };
    let direction = |label: &'static str, descending: bool| {
        MenuItem::action(label, SortDescending(descending))
            .checked(settings.sort_descending == descending)
    };
    let menus = [
        Menu::new(menu::FILE).items([MenuItem::action(menu::EXIT, Exit)]),
        Menu::new(menu::EDIT).items([
            MenuItem::action(menu::COPY_NAME, CopyName),
            MenuItem::action(menu::COPY_PATH, CopyPath),
            MenuItem::action(menu::COPY_DETAILS, CopyDetails),
        ]),
        Menu::new(menu::VIEW).items([
            MenuItem::action(menu::DRIVE_PROPERTIES, ShowDrive),
            MenuItem::action(menu::REFRESH, Refresh),
            MenuItem::separator(),
            MenuItem::submenu(Menu::new(menu::SORT_BY).items([
                sort_by(menu::NAME, SortKey::Name),
                sort_by(menu::TYPE, SortKey::Type),
                sort_by(menu::DATE_MODIFIED, SortKey::Modified),
                MenuItem::separator(),
                direction(menu::ASCENDING, false),
                direction(menu::DESCENDING, true),
            ])),
            MenuItem::separator(),
            MenuItem::action(menu::SHOW_ICON, ToggleIcon).checked(settings.show_icon),
            MenuItem::action(menu::CALCULATE_FOLDER_SIZES, ToggleFolderSizes)
                .checked(settings.calculate_folder_sizes),
            MenuItem::action(menu::ALWAYS_ON_TOP, ToggleAlwaysOnTop)
                .checked(settings.always_on_top),
        ]),
        Menu::new(menu::HELP).items([
            MenuItem::action(menu::APP_HELP, OpenHelp),
            MenuItem::action(strings::ON_GITHUB, OpenGitHub),
            MenuItem::separator(),
            MenuItem::action(strings::ABOUT, ShowAbout),
        ]),
    ];
    menus.into_iter().map(Menu::owned).collect()
}
