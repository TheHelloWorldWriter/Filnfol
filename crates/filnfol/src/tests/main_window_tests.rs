//! Tests of the `main_window` module.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use filnfol_core::attributes::{self, Attributes};
use filnfol_core::listing::SortKey;
use filnfol_core::times;
use gpui_kit::base::Root;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use tempfile::TempDir;

use super::*;
use crate::strings::{self, about};

/// A window that shows a temporary folder as if it were a drive.
struct Fixture<'a> {
    /// The temporary folder, deleted at the end.
    root: TempDir,
    /// The window.
    window: AnyWindowHandle,
    /// Its contents.
    view: Entity<MainWindow>,
    /// The test app.
    cx: &'a mut TestAppContext,
}

impl<'a> Fixture<'a> {
    /// Opens a window on a folder with `docs\\a.txt`, `docs\\b.txt`, `empty` and `zeta.txt`.
    fn new(cx: &'a mut TestAppContext) -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("docs")).unwrap();
        fs::create_dir(root.path().join("empty")).unwrap();
        fs::write(root.path().join("docs").join("a.txt"), "12345").unwrap();
        fs::write(root.path().join("docs").join("b.txt"), "123").unwrap();
        fs::write(root.path().join("zeta.txt"), "1").unwrap();

        cx.update(|cx| {
            gpui_kit::init(cx);
            actions::bind_keys(cx);
            crate::browser::bind_keys(cx);
        });
        let mut view = None;
        let window = cx.open_window(gpui_kit::size(px(820.), px(540.)), |window, cx| {
            let content = cx.new(|cx| MainWindow::new('C', Settings::default(), None, window, cx));
            view = Some(content.clone());
            Root::new(content, window, cx)
        });
        let mut this = Self { root, window: window.into(), view: view.unwrap(), cx };
        let root = this.root.path().to_path_buf();
        this.update(|view, _, cx| {
            view.browser.update(cx, |browser, cx| browser.open_root('C', root, cx));
        });
        this
    }

    /// Runs `change` in the window, then waits for everything it started.
    fn update<R>(
        &mut self,
        change: impl FnOnce(&mut MainWindow, &mut Window, &mut Context<MainWindow>) -> R,
    ) -> R {
        let view = self.view.clone();
        let result = self
            .cx
            .update_window(self.window, |_, window, cx| {
                view.update(cx, |view, cx| change(view, window, cx))
            })
            .unwrap();
        self.settle();
        result
    }

    /// Operates the window, then waits for everything it started.
    fn act<R>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let result = self
            .cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap();
        self.settle();
        result
    }

    /// Waits for background work and draws the result.
    fn settle(&mut self) {
        self.cx.run_until_parked();
        self.cx.update_window(self.window, |_, window, cx| window.render_frame(cx)).unwrap();
    }

    /// Waits until a menu has faded in or out. It cannot be operated before that.
    fn finish_animation(&mut self) {
        for _ in 0..10 {
            self.cx.executor().advance_clock(Duration::from_millis(100));
            self.settle();
        }
    }

    /// The text on the clipboard of the test, which is not the real one.
    fn clipboard(&self) -> String {
        self.cx.read_from_clipboard().and_then(|item| item.text()).unwrap_or_default()
    }

    /// The window of the open dialog, if there is one.
    fn dialog(&self) -> Option<AnyWindowHandle> {
        self.cx.windows().into_iter().find(|window| *window != self.window)
    }

    /// Operates the open dialog, then waits for everything it started.
    fn act_in_dialog<R>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let dialog = self.dialog().expect("no dialog is open");
        let result = self
            .cx
            .update_window(dialog, |_, window, cx| {
                window.render_frame(cx);
                act(window, cx)
            })
            .unwrap();
        self.settle();
        result
    }

    /// A path below the temporary folder.
    fn path(&self, name: &str) -> PathBuf {
        name.split('/').fold(self.root.path().to_path_buf(), |path, part| path.join(part))
    }

    /// The id of the row of an item.
    fn row(&self, name: &str) -> SharedString {
        self.path(name).to_string_lossy().into_owned().into()
    }

    /// Clicks the row of an item once.
    fn click(&mut self, name: &str) {
        let row = self.row(name);
        self.act(|window, cx| window.click(row, cx));
        // The next click is a new one, not the second of a double-click.
        self.cx.executor().advance_clock(Duration::from_secs(2));
    }

    /// Presses keys one after the other.
    fn press(&mut self, keys: &[&str]) {
        for key in keys {
            self.act(|window, cx| window.press(key, cx));
        }
    }

    /// Clicks a control by its id.
    fn click_control(&mut self, id: &'static str) {
        self.act(|window, cx| window.click(id, cx));
    }

    /// Whether the control with this id is there.
    fn has_control(&mut self, id: &'static str) -> bool {
        self.act(|window, _| window.try_find(id).is_some())
    }

    /// Whether the row of an item is there.
    fn has_row(&mut self, name: &str) -> bool {
        let row = self.row(name);
        self.act(|window, _| window.try_find(row).is_some())
    }

    /// The selected path, or `None` for the drive.
    fn selected(&mut self) -> Option<PathBuf> {
        self.update(|view, _, _| view.selection.item_path().map(Path::to_path_buf))
    }

    /// Checks which item is selected.
    #[track_caller]
    fn assert_selected(&mut self, name: &str) {
        assert_eq!(self.selected(), Some(self.path(name)));
    }
}

/// A click selects a folder but does not open it. A double-click does.
#[gpui_kit::test]
fn a_click_only_selects(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    assert_eq!(test.selected(), None);
    test.click("docs");
    test.assert_selected("docs");
    assert!(!test.has_row("docs/a.txt"));

    let row = test.row("docs");
    test.act(|window, cx| window.double_click(row, cx));
    assert!(test.has_row("docs/a.txt"));
    test.assert_selected("docs");
}

/// The arrow opens and closes a folder without selecting it.
#[gpui_kit::test]
fn the_arrow_does_not_select(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("zeta.txt");
    let row = test.row("docs");
    test.act(|window, cx| window.within(row.clone()).click("arrow", cx));
    assert!(test.has_row("docs/a.txt"));
    test.assert_selected("zeta.txt");
    test.act(|window, cx| window.within(row).click("arrow", cx));
    assert!(!test.has_row("docs/a.txt"));
    test.assert_selected("zeta.txt");
}

/// The keys move through the tree and stop at both ends.
#[gpui_kit::test]
fn keys_move_through_the_tree(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    test.press(&["up"]);
    test.assert_selected("docs");
    test.press(&["right"]);
    test.assert_selected("docs");
    test.press(&["right"]);
    test.assert_selected("docs/a.txt");
    test.press(&["down"]);
    test.assert_selected("docs/b.txt");
    test.press(&["left"]);
    test.assert_selected("docs");
    test.press(&["end"]);
    test.assert_selected("zeta.txt");
    test.press(&["down"]);
    test.assert_selected("zeta.txt");
    test.press(&["home", "left"]);
    test.assert_selected("docs");
    assert!(!test.has_row("docs/a.txt"));
    test.press(&["z"]);
    test.assert_selected("zeta.txt");
}

/// Closing a folder selects it if the selected item was inside.
#[gpui_kit::test]
fn closing_a_folder_selects_it(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    test.press(&["right", "right"]);
    test.assert_selected("docs/a.txt");
    let row = test.row("docs");
    test.act(|window, cx| window.within(row).click("arrow", cx));
    test.assert_selected("docs");
}

/// An empty folder says so when it is opened.
#[gpui_kit::test]
fn an_empty_folder_says_so(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("empty");
    test.press(&["right"]);
    test.act(|window, _| assert!(!window.find_all_by_label("Empty").is_empty()));
}

/// Selecting a folder counts it, and selecting something else ends that count.
#[gpui_kit::test]
fn the_count_follows_the_selection(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    let count = test.update(|view, _, cx| {
        let count = view.properties.read(cx).count().unwrap().clone();
        let totals = count.read(cx).totals();
        assert!(count.read(cx).is_finished());
        assert_eq!((totals.files, totals.folders, totals.size), (2, 0, 8));
        count.downgrade()
    });
    test.click("zeta.txt");
    test.update(|view, _, cx| assert!(view.properties.read(cx).count().is_none()));
    assert!(count.upgrade().is_none());
}

/// Refreshing shows changes and keeps open folders. If the selected item is gone, the folder
/// around it is selected.
#[gpui_kit::test]
fn refresh_shows_changes(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    test.press(&["right", "right"]);
    test.assert_selected("docs/a.txt");
    fs::write(test.path("docs/new.txt"), "").unwrap();
    fs::remove_file(test.path("docs/a.txt")).unwrap();
    test.press(&["f5"]);
    assert!(test.has_row("docs/new.txt"));
    assert!(!test.has_row("docs/a.txt"));
    test.assert_selected("docs");
}

/// A drive has only Properties; the chosen tab comes back with the next item.
#[gpui_kit::test]
fn the_chosen_tab_comes_back(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("zeta.txt");
    test.press(&["ctrl-3"]);
    test.update(|view, _, _| assert_eq!(view.current_page(), Page::Dates));
    test.press(&["ctrl-d"]);
    assert_eq!(test.selected(), None);
    test.update(|view, _, _| {
        assert_eq!(view.pages(), [Page::Properties]);
        assert_eq!(view.current_page(), Page::Properties);
    });
    test.click("docs");
    test.update(|view, _, _| assert_eq!(view.current_page(), Page::Dates));
}

/// Apply writes the attributes that were changed.
#[gpui_kit::test]
fn attributes_can_be_changed(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    let file = test.path("zeta.txt");
    test.click("zeta.txt");
    test.press(&["ctrl-2"]);
    test.click_control("Hidden");
    assert!(!attributes::read(&file).unwrap().hidden);
    test.click_control("apply");
    assert!(attributes::read(&file).unwrap().hidden);
}

/// The date dialog writes a new date, but leaves an unchanged one alone to the last digit.
#[gpui_kit::test]
fn dates_can_be_changed(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    let file = test.path("zeta.txt");
    let old = SystemTime::UNIX_EPOCH + Duration::new(1_000_000_000, 123_456_700);
    times::write(&file, times::TimeKind::Modified, old).unwrap();
    test.click("zeta.txt");
    test.press(&["ctrl-3"]);

    let change_modified = ("change", times::TimeKind::Modified as usize);
    test.act(|window, cx| window.click(change_modified, cx));
    test.act_in_dialog(|window, cx| window.click("change", cx));
    assert_eq!(times::read(&file).unwrap().modified, Some(old));
    assert!(test.dialog().is_none());

    test.act(|window, cx| window.click(change_modified, cx));
    test.act_in_dialog(|window, cx| window.click("now", cx));
    test.act_in_dialog(|window, cx| window.click("change", cx));
    let new = times::read(&file).unwrap().modified.unwrap();
    assert!(SystemTime::now().duration_since(new).unwrap() < Duration::from_secs(60));
    assert!(test.dialog().is_none());
    test.update(|view, _, cx| {
        assert_eq!(view.dates.read(cx).times().unwrap().modified, Some(new));
    });
}

/// In the date dialog, Enter changes the date and Escape does not. On a button, Enter presses it.
#[gpui_kit::test]
fn keys_work_in_the_date_dialog(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    let file = test.path("zeta.txt");
    let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    times::write(&file, times::TimeKind::Modified, old).unwrap();
    test.click("zeta.txt");
    test.press(&["ctrl-3"]);
    let change_modified = ("change", times::TimeKind::Modified as usize);

    test.act(|window, cx| window.click(change_modified, cx));
    test.act_in_dialog(|window, cx| window.click("now", cx));
    test.act_in_dialog(|window, cx| window.press("escape", cx));
    assert!(test.dialog().is_none());
    assert_eq!(times::read(&file).unwrap().modified, Some(old));

    test.act(|window, cx| window.click(change_modified, cx));
    test.act_in_dialog(|window, cx| window.click("now", cx));
    let mut presses = 0;
    while test.act_in_dialog(|window, _| window.find("cancel").focused()) != Some(true) {
        assert!(presses < 20, "Tab does not reach Cancel");
        test.act_in_dialog(|window, cx| window.press("tab", cx));
        presses += 1;
    }
    test.act_in_dialog(|window, cx| window.press("enter", cx));
    assert!(test.dialog().is_none());
    assert_eq!(times::read(&file).unwrap().modified, Some(old));

    // The time field has the focus at the start.
    test.act(|window, cx| window.click(change_modified, cx));
    test.act_in_dialog(|window, cx| window.press("up", cx));
    test.act_in_dialog(|window, cx| window.press("enter", cx));
    assert!(test.dialog().is_none());
    assert_ne!(times::read(&file).unwrap().modified, Some(old));
}

/// A dialog that cannot write the date stays open and says why.
#[gpui_kit::test]
fn a_failed_change_keeps_the_dialog_open(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    let old = SystemTime::UNIX_EPOCH;
    times::write(&test.path("zeta.txt"), times::TimeKind::Modified, old).unwrap();
    test.click("zeta.txt");
    test.press(&["ctrl-3"]);
    test.act(|window, cx| window.click(("change", times::TimeKind::Modified as usize), cx));
    fs::remove_file(test.path("zeta.txt")).unwrap();
    test.act_in_dialog(|window, cx| window.click("now", cx));
    test.act_in_dialog(|window, cx| window.click("change", cx));
    assert!(test.dialog().is_some());
}

/// F1 opens the online help in the browser.
#[gpui_kit::test]
fn f1_opens_the_help(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.press(&["f1"]);
    assert_eq!(test.cx.opened_url().as_deref(), Some(links::HELP));
}

/// About opens from the menu, and the window reacts to the first click after it.
#[gpui_kit::test]
fn the_window_reacts_after_a_dialog_from_a_menu(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.act(|window, cx| window.click(("menu", 3usize), cx));
    test.finish_animation();
    test.press(&["down", "down", "down", "enter"]);
    test.finish_animation();
    test.act_in_dialog(|window, cx| window.press("escape", cx));
    assert!(test.dialog().is_none());
    test.click("zeta.txt");
    test.assert_selected("zeta.txt");
}

/// A click on the icon in About shows the one of 1997, and another one brings the new one back.
#[gpui_kit::test]
fn a_click_on_the_icon_in_about_shows_the_original(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.act(|window, cx| crate::about_dialog::open(window, cx));
    let shows = |test: &mut Fixture, name: &str| {
        test.act_in_dialog(|window, _| window.find("icon").label() == Some(name))
    };
    assert!(shows(&mut test, strings::APP_NAME));
    test.act_in_dialog(|window, cx| window.click("icon", cx));
    assert!(shows(&mut test, about::ORIGINAL_ICON));
    test.act_in_dialog(|window, cx| window.click("icon", cx));
    assert!(shows(&mut test, strings::APP_NAME));
}

/// The Edit menu copies the name and all details of a file, and a shortcut its path.
#[gpui_kit::test]
fn a_file_can_be_copied_as_text(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    test.press(&["right"]);
    test.click("docs/a.txt");
    let path = test.path("docs/a.txt").to_string_lossy().into_owned();
    test.press(&["f10", "right", "enter"]);
    assert_eq!(test.clipboard(), "a.txt");
    test.press(&["ctrl-shift-c"]);
    assert_eq!(test.clipboard(), path);
    test.press(&["f10", "right", "down", "down", "enter"]);
    let copied = test.clipboard();
    let lines: Vec<_> = copied.split("\r\n").collect();
    assert_eq!(lines[..2], ["Name: a.txt".to_owned(), format!("Path: {path}")]);
    for name in ["Type", "Size", "Size on disk", "Attributes", "Created", "Modified", "Accessed"] {
        let start = format!("{name}: ");
        assert_eq!(lines.iter().filter(|line| line.starts_with(&start)).count(), 1, "{copied}");
    }
    assert!(lines.contains(&"Size: 5 bytes"), "{copied}");
}

/// The details of a folder have its contents, or no figures at all if it was not counted.
#[gpui_kit::test]
fn a_folder_is_copied_with_its_count(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    let details = test.update(|view, _, cx| view.details_text(cx));
    assert!(details.contains("Contains: 2 files, 0 folders\r\n"), "{details}");
    assert!(details.contains("Directory"), "{details}");
    let settings = test.update(|view, window, cx| {
        view.on_toggle_folder_sizes(&ToggleFolderSizes, window, cx);
        view.details_text(cx)
    });
    assert!(!settings.contains("Contains") && !settings.contains("Size"), "{settings}");
}

/// A drive has its own details, without attributes and dates.
#[gpui_kit::test]
fn a_drive_is_copied_with_its_space(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.press(&["ctrl-d", "ctrl-shift-c"]);
    assert_eq!(test.clipboard(), "C:\\");
    let details = test.update(|view, _, cx| view.details_text(cx));
    for name in ["Path", "Type", "Capacity", "Free space", "Free clusters"] {
        assert!(details.contains(&format!("\r\n{name}: ")), "{details}");
    }
    assert!(!details.contains("Attributes") && !details.contains("Created"), "{details}");
}

/// F10 opens the menus, the arrow keys reach a submenu, and Escape goes back one step at a time.
#[gpui_kit::test]
fn keys_operate_the_menus(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    test.press(&["f10"]);
    assert!(test.has_control("popup-menu"));
    // View, then past Drive Info and Refresh to Sort By.
    test.press(&["right", "right", "down", "down", "right"]);
    assert!(test.has_control("submenu"));
    test.press(&["escape"]);
    assert!(!test.has_control("submenu") && test.has_control("popup-menu"));
    test.press(&["right", "down", "enter"]);
    assert!(!test.has_control("popup-menu"));
    assert_eq!(test.update(|view, _, _| view.settings.sort_by), SortKey::Type);

    // The tree has the focus again.
    test.press(&["f10", "escape", "down"]);
    test.assert_selected("empty");
}

/// A choice is saved at once, not only when the app closes.
#[gpui_kit::test]
fn choices_are_saved_at_once(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    let file = test.root.path().join("settings.json");
    test.update(|view, window, cx| {
        view.settings_file = Some(file.clone());
        view.on_toggle_icon(&ToggleIcon, window, cx);
    });
    assert!(!Settings::load(&file).show_icon);
}

/// The status bar explains what is highlighted in the menus, and then shows the path again.
#[gpui_kit::test]
fn the_status_bar_explains_the_menus(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    let status = |test: &mut Fixture| test.update(|view, _, cx| view.status(cx));
    let path = status(&mut test);
    test.act(|window, cx| window.click(("menu", 2usize), cx));
    assert_eq!(status(&mut test), "Contains commands for customizing the main window.");
    test.press(&["down"]);
    assert_eq!(status(&mut test), "Shows current drive information.");
    test.press(&["down", "down", "right", "down"]);
    assert_eq!(status(&mut test), "Sorts items by type.");
    test.press(&["escape", "escape"]);
    assert_eq!(status(&mut test), path);
}

/// Every menu, submenu and command has a hint.
#[test]
fn all_menus_have_hints() {
    fn check(menu: &gpui_kit::OwnedMenu) {
        assert!(strings::menu_hint(&menu.name).is_some(), "{}", menu.name);
        for item in &menu.items {
            match item {
                gpui_kit::OwnedMenuItem::Submenu(submenu) => check(submenu),
                gpui_kit::OwnedMenuItem::Action { name, .. } => {
                    assert!(strings::menu_hint(name).is_some(), "{name}");
                }
                _ => {}
            }
        }
    }
    actions::menus(&Settings::default()).iter().for_each(check);
}

/// A click next to an open menu closes it and does nothing else.
#[gpui_kit::test]
fn a_click_next_to_a_menu_closes_it(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    test.act(|window, cx| window.click(("menu", 0usize), cx));
    assert!(test.has_control("popup-menu"));
    test.click("zeta.txt");
    assert!(!test.has_control("popup-menu"));
    test.assert_selected("docs");
}

/// Down stops at the last item even if a note follows it, and starts at the first item.
#[gpui_kit::test]
fn down_does_not_go_around(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    fs::remove_file(test.path("zeta.txt")).unwrap();
    test.press(&["f5", "down"]);
    test.assert_selected("docs");
    test.press(&["down", "right", "down"]);
    test.assert_selected("empty");
}

/// The shortcuts still work after the control with the focus has disappeared.
#[gpui_kit::test]
fn the_focus_is_never_lost(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.update(|view, window, cx| {
        view.on_toggle_folder_sizes(&ToggleFolderSizes, window, cx);
    });
    test.click("docs");
    let mut presses = 0;
    while test.update(|view, _, cx| view.properties.read(cx).count().is_none()) {
        assert!(presses < 20, "Tab does not reach the button");
        test.press(&["tab"]);
        test.press(&["space"]);
        presses += 1;
    }
    test.press(&["ctrl-3"]);
    test.update(|view, _, _| assert_eq!(view.current_page(), Page::Dates));
}

/// Tab goes through all controls and comes back to the tree.
#[gpui_kit::test]
fn tab_reaches_the_tree(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    test.click("docs");
    test.press(&["tab"]);
    test.press(&["down"]);
    test.assert_selected("docs");
    let mut presses = 0;
    while test.selected() == Some(test.path("docs")) {
        assert!(presses < 20, "Tab does not reach the tree");
        test.press(&["escape", "tab", "end"]);
        presses += 1;
    }
    test.assert_selected("zeta.txt");
    test.press(&["shift-tab", "home"]);
    test.assert_selected("zeta.txt");
}

/// Whatever order the answers come in, the tabs show the item selected last.
#[gpui_kit::test(iterations = 20)]
fn late_answers_are_dropped(cx: &mut TestAppContext) {
    let mut test = Fixture::new(cx);
    let (first, last) = (test.path("docs/a.txt"), test.path("zeta.txt"));
    let hidden = Attributes { hidden: true, ..Attributes::default() };
    attributes::change(&first, Attributes::default(), hidden).unwrap();
    times::write(&first, times::TimeKind::Modified, SystemTime::UNIX_EPOCH).unwrap();
    test.update(|view, window, cx| {
        for path in [first, last.clone()] {
            view.show(Selection::Item { path, is_folder: false }, window, cx);
        }
    });
    let modified = times::read(&last).unwrap().modified;
    test.update(|view, _, cx| {
        assert_eq!(view.properties.read(cx).size(), Some(1));
        assert!(!view.attributes.read(cx).saved().unwrap().hidden);
        assert_eq!(view.dates.read(cx).times().unwrap().modified, modified);
    });
}
