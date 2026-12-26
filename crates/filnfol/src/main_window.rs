//! The window: title bar with menus, browser, tabs and status bar.

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use gpui_kit::component::link::Link;
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::status_bar::StatusBar;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Theme, TitleBar, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, Image, ImageFormat, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, SharedString, Styled as _, Subscription,
    Window, WindowBounds, div, img, px,
};

use crate::actions::{
    self, Exit, OpenWebsite, Refresh, ShowAbout, ShowAttributes, ShowDates, ShowDrive,
    ShowProperties, SortBy, SortDescending, ToggleAlwaysOnTop, ToggleFolderSizes, ToggleIcon,
};
use crate::always_on_top;
use crate::attributes_tab::AttributesTab;
use crate::browser::{Browser, BrowserEvent};
use crate::dates_tab::DatesTab;
use crate::properties_tab::PropertiesTab;
use crate::selection::Selection;
use crate::settings::Settings;

/// The web page of the project.
const WEBSITE: &str = env!("CARGO_PKG_REPOSITORY");

/// Narrowest and widest panel with the tree.
const PANEL_WIDTHS: (Pixels, Pixels) = (px(180.), px(600.));

/// The app icon.
static APP_ICON: LazyLock<Arc<Image>> = LazyLock::new(|| {
    let svg = include_bytes!("../assets/filnfol.svg");
    Arc::new(Image::from_bytes(ImageFormat::Svg, svg.to_vec()))
});

/// A tab of the right panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// What it is and how much space it takes.
    Properties,
    /// Archive, hidden, read-only and system.
    Attributes,
    /// Created, modified and accessed.
    Dates,
}

impl Page {
    /// All tabs in display order.
    const ALL: [Self; 3] = [Self::Properties, Self::Attributes, Self::Dates];

    /// The label of the tab.
    fn label(self) -> &'static str {
        match self {
            Self::Properties => "Properties",
            Self::Attributes => "Attributes",
            Self::Dates => "Dates",
        }
    }
}

/// The only window of the app.
pub struct MainWindow {
    /// The user's choices.
    settings: Settings,
    /// Where they are saved; `None` to not save them.
    settings_file: Option<PathBuf>,
    /// The menu bar.
    menu_bar: Entity<AppMenuBar>,
    /// The left panel.
    browser: Entity<Browser>,
    /// The first tab.
    properties: Entity<PropertiesTab>,
    /// The second tab.
    attributes: Entity<AttributesTab>,
    /// The third tab.
    dates: Entity<DatesTab>,
    /// The tab the user chose. A drive shows only Properties, whatever this says.
    page: Page,
    /// What is selected.
    selection: Selection,
    /// Keeps the event handlers alive.
    _subscriptions: Vec<Subscription>,
}

impl MainWindow {
    /// The contents of the window, starting with `drive`.
    pub fn new(
        drive: char,
        settings: Settings,
        settings_file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let menu_bar = AppMenuBar::new(cx);
        actions::update_menus(&menu_bar, &settings, cx);
        always_on_top::set(window, settings.always_on_top);

        let browser = cx.new(|cx| Browser::new(drive, settings.sort_order(), window, cx));
        browser.update(cx, |browser, cx| browser.focus_tree(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&browser, window, |this, _, event, window, cx| match event {
                BrowserEvent::Selected(selection) => this.show(selection.clone(), window, cx),
                BrowserEvent::DriveNamed => this.update_drive_name(cx),
            }),
            cx.observe_window_appearance(window, |_, window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
            }),
            cx.observe_window_bounds(window, |this, window, _| this.remember_bounds(window)),
            cx.on_release(|this, _| this.save_settings()),
            // Without a focus the shortcuts would stop working.
            cx.on_focus_lost(window, |this, window, cx| {
                if !window.has_active_dialog(cx) {
                    this.browser.update(cx, |browser, cx| browser.focus_tree(window, cx));
                }
            }),
        ];

        let mut this = Self {
            properties: cx
                .new(|_| PropertiesTab::new(settings.show_icon, settings.calculate_folder_sizes)),
            attributes: cx.new(|_| AttributesTab::new()),
            dates: cx.new(|_| DatesTab::new()),
            settings,
            settings_file,
            menu_bar,
            browser,
            page: Page::Properties,
            selection: Selection::Drive(drive),
            _subscriptions: subscriptions,
        };
        this.show(Selection::Drive(drive), window, cx);
        this
    }

    /// Shows a selection in all tabs.
    fn show(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name_of(&selection, cx);
        let item = selection.item_path().map(ToOwned::to_owned);
        self.properties.update(cx, |tab, cx| tab.show(selection.clone(), name, window, cx));
        self.attributes.update(cx, |tab, cx| tab.show(item.clone(), cx));
        self.dates.update(cx, |tab, cx| tab.show(item, cx));
        self.selection = selection;
        cx.notify();
    }

    /// The name of a selection.
    fn name_of(&self, selection: &Selection, cx: &App) -> SharedString {
        match selection {
            Selection::Drive(_) => self.browser.read(cx).drive().name(),
            Selection::Item { path, .. } => {
                let name = path.file_name().unwrap_or(path.as_os_str());
                name.to_string_lossy().into_owned().into()
            }
        }
    }

    /// Updates the name of the selected drive after it answered.
    fn update_drive_name(&mut self, cx: &mut Context<Self>) {
        if matches!(self.selection, Selection::Drive(_)) {
            let name = self.name_of(&self.selection, cx);
            self.properties.update(cx, |tab, cx| tab.set_name(name, cx));
            cx.notify();
        }
    }

    /// The path of the selection, or the name and kind of a drive.
    fn status(&self, cx: &App) -> SharedString {
        match &self.selection {
            Selection::Drive(_) => {
                let drive = self.browser.read(cx).drive();
                match drive.kind_note() {
                    Some(kind) => format!("{} - {kind}", drive.name()).into(),
                    None => drive.name(),
                }
            }
            Selection::Item { path, .. } => path.to_string_lossy().into_owned().into(),
        }
    }

    /// The tabs that apply to the selection.
    fn pages(&self) -> &'static [Page] {
        match self.selection {
            Selection::Drive(_) => &Page::ALL[..1],
            Selection::Item { .. } => &Page::ALL,
        }
    }

    /// The tab that is shown.
    fn current_page(&self) -> Page {
        if self.pages().contains(&self.page) { self.page } else { Page::Properties }
    }

    /// Opens a tab if it applies to the selection.
    fn open_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.pages().contains(&page) {
            self.page = page;
            cx.notify();
        }
    }

    /// Changes the settings and updates the menus.
    fn change_settings(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        change(&mut self.settings);
        actions::update_menus(&self.menu_bar, &self.settings, cx);
    }

    /// Changes the order of the tree.
    fn change_order(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        self.change_settings(change, cx);
        let order = self.settings.sort_order();
        self.browser.update(cx, |browser, cx| browser.set_order(order, cx));
    }

    /// Notes the size of the window for the next run.
    fn remember_bounds(&mut self, window: &Window) {
        let bounds = window.window_bounds();
        self.settings.is_maximized = matches!(bounds, WindowBounds::Maximized(_));
        let size = bounds.get_bounds().size;
        self.settings.window_width = size.width.into();
        self.settings.window_height = size.height.into();
    }

    /// Saves the settings. The app is closing then, so a failure only means defaults next time.
    fn save_settings(&self) {
        if let Some(file) = &self.settings_file {
            self.settings.save(file).ok();
        }
    }

    /// Shows or hides the Windows icon.
    fn on_toggle_icon(&mut self, _: &ToggleIcon, _: &mut Window, cx: &mut Context<Self>) {
        self.change_settings(|settings| settings.show_icon = !settings.show_icon, cx);
        let show = self.settings.show_icon;
        self.properties.update(cx, |tab, cx| tab.set_show_icon(show, cx));
    }

    /// Turns counting of selected folders on or off.
    fn on_toggle_folder_sizes(
        &mut self,
        _: &ToggleFolderSizes,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_settings(
            |settings| settings.calculate_folder_sizes = !settings.calculate_folder_sizes,
            cx,
        );
        let calculate = self.settings.calculate_folder_sizes;
        self.properties.update(cx, |tab, cx| tab.set_calculate_folder_sizes(calculate, cx));
    }

    /// Keeps the window above others, or stops doing so.
    fn on_toggle_always_on_top(
        &mut self,
        _: &ToggleAlwaysOnTop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_settings(|settings| settings.always_on_top = !settings.always_on_top, cx);
        always_on_top::set(window, self.settings.always_on_top);
    }

    /// Reads everything shown again.
    fn on_refresh(&mut self, _: &Refresh, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.update(cx, |browser, cx| browser.refresh(window, cx));
    }

    /// Shows name, version and copyright.
    fn on_about(&mut self, _: &ShowAbout, window: &mut Window, cx: &mut Context<Self>) {
        // The dialog gives the focus back to where it was, which must not be the closing menu.
        self.browser.update(cx, |browser, cx| browser.focus_tree(window, cx));
        cx.defer_in(window, |_, window, cx| Self::open_about(window, cx));
    }

    /// Opens the About dialog.
    fn open_about(window: &mut Window, cx: &mut App) {
        window.open_dialog(cx, |dialog, _, cx| {
            dialog.title("About Filnfol").w(px(360.)).child(
                h_flex()
                    .items_start()
                    .gap_4()
                    .child(img(APP_ICON.clone()).flex_none().size_12())
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .text_sm()
                            .child(concat!("Version ", env!("CARGO_PKG_VERSION")))
                            .child("Browse a drive and inspect its files and folders.")
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("© 1997-2026 The Hello World Writer"),
                            )
                            .child(Link::new("website").href(WEBSITE).child("Filnfol on GitHub")),
                    ),
            )
        });
    }

    /// The tabs and the one that is open.
    fn render_pages(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = self.pages();
        let current = self.current_page();
        v_flex()
            .size_full()
            .child(
                TabBar::new("pages")
                    .underline()
                    .px_4()
                    .pt_1()
                    .selected_index(pages.iter().position(|page| *page == current).unwrap_or(0))
                    .children(pages.iter().map(|page| Tab::new().label(page.label())))
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.open_page(Page::ALL[*ix], cx);
                    })),
            )
            .child(div().flex_1().min_h_0().map(|this| match current {
                Page::Properties => this.child(self.properties.clone()),
                Page::Attributes => this.child(self.attributes.clone()),
                Page::Dates => this.child(self.dates.clone()),
            }))
    }
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let window = cx.weak_entity();
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(|_: &Exit, window, _| window.remove_window())
            .on_action(|_: &OpenWebsite, _, cx| cx.open_url(WEBSITE))
            .on_action(cx.listener(|this, _: &ShowDrive, _, cx| {
                this.browser.update(cx, |browser, cx| browser.select_drive(cx));
            }))
            .on_action(cx.listener(Self::on_refresh))
            .on_action(cx.listener(|this, SortBy(key): &SortBy, _, cx| {
                this.change_order(|settings| settings.sort_by = *key, cx);
            }))
            .on_action(cx.listener(|this, SortDescending(descending): &SortDescending, _, cx| {
                this.change_order(|settings| settings.sort_descending = *descending, cx);
            }))
            .on_action(cx.listener(Self::on_toggle_icon))
            .on_action(cx.listener(Self::on_toggle_folder_sizes))
            .on_action(cx.listener(Self::on_toggle_always_on_top))
            .on_action(cx.listener(Self::on_about))
            .on_action(cx.listener(|this, _: &ShowProperties, _, cx| {
                this.open_page(Page::Properties, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowAttributes, _, cx| {
                this.open_page(Page::Attributes, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowDates, _, cx| {
                this.open_page(Page::Dates, cx);
            }))
            .child(
                TitleBar::new().child(
                    h_flex()
                        .gap_2()
                        .child(img(APP_ICON.clone()).flex_none().size_4())
                        .child(self.menu_bar.clone()),
                ),
            )
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("panels")
                        .on_resize(move |panels, _, cx| {
                            if let Some(width) = panels.read(cx).sizes().first().copied() {
                                window
                                    .update(cx, |this, _| this.settings.panel_width = width.into())
                                    .ok();
                            }
                        })
                        .child(
                            resizable_panel()
                                .size(px(self.settings.panel_width))
                                .size_range(PANEL_WIDTHS.0..PANEL_WIDTHS.1)
                                .fixed()
                                .child(self.browser.clone()),
                        )
                        .child(resizable_panel().child(self.render_pages(cx))),
                ),
            )
            .child(StatusBar::new().left(div().id("status").truncate().child(self.status(cx))))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    use filnfol_core::attributes::{self, Attributes};
    use filnfol_core::times;
    use gpui_kit::base::Root;
    use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
    use gpui_kit::{AnyWindowHandle, TestAppContext};
    use tempfile::TempDir;

    use super::*;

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
                let content =
                    cx.new(|cx| MainWindow::new('C', Settings::default(), None, window, cx));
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

        /// Waits until a dialog has faded in or out. It cannot be operated before that.
        fn finish_animation(&mut self) {
            for _ in 0..10 {
                self.cx.executor().advance_clock(Duration::from_millis(100));
                self.settle();
            }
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
        test.act(|window, cx| assert!(window.has_active_dialog(cx)));
        test.finish_animation();
        test.click_control("change");
        assert_eq!(times::read(&file).unwrap().modified, Some(old));
        test.act(|window, cx| assert!(!window.has_active_dialog(cx)));
        test.finish_animation();

        test.act(|window, cx| window.click(change_modified, cx));
        test.act(|window, cx| assert!(window.has_active_dialog(cx)));
        test.finish_animation();
        test.click_control("now");
        test.click_control("change");
        let new = times::read(&file).unwrap().modified.unwrap();
        assert!(SystemTime::now().duration_since(new).unwrap() < Duration::from_secs(60));
        test.act(|window, cx| assert!(!window.has_active_dialog(cx)));
    }

    /// A dialog opened from a menu does not swallow the first click after it.
    #[gpui_kit::test]
    fn the_window_reacts_after_a_dialog_from_a_menu(cx: &mut TestAppContext) {
        let mut test = Fixture::new(cx);
        test.act(|window, cx| window.within("app-menu-bar").within(2usize).click("menu", cx));
        test.finish_animation();
        test.press(&["down", "down", "enter"]);
        test.finish_animation();
        test.act(|window, cx| assert!(window.has_active_dialog(cx)));
        test.press(&["escape"]);
        test.finish_animation();
        test.act(|window, cx| assert!(!window.has_active_dialog(cx)));
        test.click("zeta.txt");
        test.assert_selected("zeta.txt");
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
}
