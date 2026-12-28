//! The main window: menu bar, browser, tabs and status bar.

use std::path::PathBuf;

use gpui_kit::base::{Tab, Tabs, h_resizable, resizable_panel};
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClipboardItem, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, SharedString, Styled as _, Subscription,
    Window, WindowBounds, div, px,
};

use crate::about_dialog;
use crate::actions::{
    self, CopyDetails, CopyName, CopyPath, Exit, OpenGitHub, OpenHelp, Refresh, ShowAbout,
    ShowAttributes, ShowDates, ShowDrive, ShowProperties, SortBy, SortDescending,
    ToggleAlwaysOnTop, ToggleFolderSizes, ToggleIcon, ToggleMenuBar,
};
use crate::attributes_tab::AttributesTab;
use crate::browser::{Browser, BrowserEvent};
use crate::dates_tab::DatesTab;
use crate::links;
use crate::look::{self, Look};
use crate::menu_bar::MenuBar;
use crate::native_window;
use crate::properties_tab::PropertiesTab;
use crate::selection::Selection;
use crate::settings::{Settings, WindowPosition};
use crate::strings::{self, copied, tabs};

/// Space between the panels, and between them and the edges of the window.
const GAP: Pixels = px(12.);

/// Height of the tabs above the page.
const TAB_HEIGHT: Pixels = px(28.);

/// How far the selected tab reaches above and over the tabs next to it.
const TAB_OVERLAP: Pixels = px(2.);

/// Narrowest and widest panel with the tree.
const PANEL_WIDTHS: (Pixels, Pixels) = (px(180.), px(600.));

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
            Self::Properties => tabs::PROPERTIES,
            Self::Attributes => tabs::ATTRIBUTES,
            Self::Dates => tabs::DATES,
        }
    }
}

/// The main window.
pub struct MainWindow {
    /// The user's choices.
    settings: Settings,
    /// Where they are saved; `None` to not save them.
    settings_file: Option<PathBuf>,
    /// The menu bar.
    menu_bar: Entity<MenuBar>,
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
        let menu_bar = cx.new(|cx| MenuBar::new(actions::menus(&settings), window, cx));
        native_window::set_always_on_top(window, settings.always_on_top);
        native_window::color_title_bar(window, cx);

        let browser = cx.new(|cx| Browser::new(drive, settings.sort_order(), window, cx));
        browser.update(cx, |browser, cx| browser.focus_tree(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&browser, window, |this, _, event, window, cx| match event {
                BrowserEvent::Selected(selection) => this.show(selection.clone(), window, cx),
                BrowserEvent::DriveNamed => this.update_drive_name(cx),
            }),
            cx.observe_window_appearance(window, |_, window, cx| {
                look::sync(Some(window), cx);
            }),
            cx.observe_window_bounds(window, |this, window, cx| this.remember_bounds(window, cx)),
            cx.on_release(|this, _| this.save_settings()),
            // Without a focus the shortcuts would stop working.
            cx.on_focus_lost(window, |this, window, cx| {
                this.browser.update(cx, |browser, cx| browser.focus_tree(window, cx));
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

    /// The hint for the open menu, or else the path of the selection or the name and kind of a
    /// drive.
    fn status(&self, cx: &App) -> SharedString {
        let highlighted = self.menu_bar.read(cx).highlighted_name();
        if let Some(hint) = highlighted.and_then(|name| strings::menu_hint(&name)) {
            return hint.into();
        }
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

    /// Everything the tabs tell about the selection, one detail per line.
    fn details_text(&self, cx: &App) -> String {
        let properties = self.properties.read(cx);
        let mut rows = properties.copied_rows(cx);
        rows.extend(self.attributes.read(cx).summary().map(|names| (copied::ATTRIBUTES, names)));
        let dates = self.dates.read(cx).rows().into_iter().flatten();
        rows.extend(dates.map(|(kind, date)| (strings::date_kind(kind), date)));
        let lines = rows.iter().map(|(name, value)| strings::copied_detail(name, value));
        // Older Windows programs show other line ends as a single line.
        lines.chain(properties.left_out(cx)).collect::<Vec<_>>().join("\r\n")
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

    /// Changes and saves the settings, and updates the menus.
    fn change_settings(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        change(&mut self.settings);
        self.save_settings();
        let menus = actions::menus(&self.settings);
        self.menu_bar.update(cx, |menu_bar, cx| menu_bar.set_menus(menus, cx));
    }

    /// Changes the order of the tree.
    fn change_order(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        self.change_settings(change, cx);
        let order = self.settings.sort_order();
        self.browser.update(cx, |browser, cx| browser.set_order(order, cx));
    }

    /// Notes the size and place of the window for the next run.
    fn remember_bounds(&mut self, window: &Window, cx: &App) {
        let bounds = window.window_bounds();
        self.settings.is_maximized = matches!(bounds, WindowBounds::Maximized(_));
        let bounds = bounds.get_bounds();
        self.settings.window_width = bounds.size.width.into();
        self.settings.window_height = bounds.size.height.into();
        let monitor = window.display(cx).and_then(|display| display.uuid().ok());
        self.settings.window_position = monitor.map(|id| WindowPosition {
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            monitor: id.to_string(),
        });
    }

    /// Saves the settings. A failure is ignored, so that the app also runs from a read-only folder.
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
        native_window::set_always_on_top(window, self.settings.always_on_top);
    }

    /// Reads everything shown again.
    fn on_refresh(&mut self, _: &Refresh, window: &mut Window, cx: &mut Context<Self>) {
        self.browser.update(cx, |browser, cx| browser.refresh(window, cx));
    }

    /// The tabs, and the page of the open one with its two frames.
    fn render_pages(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current = self.current_page();
        let content = match current {
            Page::Properties => self.properties.clone().into_any_element(),
            Page::Attributes => self.attributes.clone().into_any_element(),
            Page::Dates => self.dates.clone().into_any_element(),
        };
        let header = self.properties.update(cx, |tab, cx| tab.render_header(window, cx));
        let page = v_flex()
            .size_full()
            .p_3()
            .gap_3()
            .bg(look.face)
            .rounded(look::RADIUS)
            .rounded_tl(px(0.))
            .shadow(look.raised())
            .child(header)
            .child(look.etched().flex_1().min_h_0().child(content));
        // The tabs come last, because the selected one covers the edge of the page.
        div()
            .relative()
            .size_full()
            .pt(TAB_HEIGHT)
            .child(page)
            .child(self.render_tabs(current, look, cx))
    }

    /// The row of tabs.
    fn render_tabs(&self, current: Page, look: Look, cx: &Context<Self>) -> impl IntoElement {
        let pages = self.pages();
        let current_ix = pages.iter().position(|page| *page == current);
        let tab = |ix: usize, page: Page| {
            let is_current = page == current;
            // Tabs are drawn from left to right, so the one after the selected tab would cover its
            // edge. It starts next to it instead.
            let is_before = current_ix == Some(ix + 1);
            let is_after = current_ix.is_some_and(|current| current + 1 == ix);
            let edges = if is_before {
                look.raised_tab_before()
            } else if is_after {
                look.raised_tab_after()
            } else {
                look.raised_tab()
            };
            Tab::new(("page", ix))
                .accessibility_label(page.label())
                .selected(is_current)
                .set_position(ix + 1, pages.len())
                .bg(look.face)
                .rounded_t(px(4.))
                .shadow(edges.clone())
                .focus_visible(|style| style.shadow(look.focused(edges)))
                .child(page.label())
                .on_click(cx.listener(move |this, _, _, cx| this.open_page(page, cx)))
                .map(|this| {
                    if is_current {
                        // Down to the end of the page's top line.
                        this.h(TAB_HEIGHT + look.line())
                            .px(px(17.))
                            .ml(-TAB_OVERLAP)
                            .font_weight(FontWeight::BOLD)
                    } else {
                        this.h(TAB_HEIGHT - TAB_OVERLAP).mt(TAB_OVERLAP).px(px(14.))
                    }
                })
                .when(is_before, |this| this.rounded_tr(px(0.)))
                .when(is_after, |this| {
                    // One line of space, because the position may not be a whole pixel.
                    this.rounded_tl(px(0.)).ml(look.line()).pl(px(14.) - TAB_OVERLAP - look.line())
                })
        };
        Tabs::new("pages")
            .absolute()
            .top_0()
            .left(TAB_OVERLAP)
            .flex()
            .items_start()
            .children(pages.iter().enumerate().map(|(ix, page)| tab(ix, *page)))
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        let this = cx.weak_entity();
        let tree_focus = self.browser.read(cx).tree_focus(cx);
        let is_tree_interrupted = self.menu_bar.read(cx).has_interrupted(&tree_focus);
        self.browser.update(cx, |browser, _| browser.set_interrupted(is_tree_interrupted));
        v_flex()
            .size_full()
            .bg(look.face)
            .text_color(look.ink)
            .text_size(look::TEXT_SIZE)
            .on_action(|_: &Exit, window, _| window.remove_window())
            .on_action(|_: &OpenHelp, _, cx| cx.open_url(links::HELP))
            .on_action(|_: &OpenGitHub, _, cx| cx.open_url(links::GITHUB))
            .on_action(cx.listener(|this, _: &CopyName, _, cx| {
                copy(this.name_of(&this.selection, cx).to_string(), cx);
            }))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
                copy(this.selection.path().to_string_lossy().into_owned(), cx);
            }))
            .on_action(cx.listener(|this, _: &CopyDetails, _, cx| {
                copy(this.details_text(cx), cx);
            }))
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
            .on_action(cx.listener(|this, _: &ToggleMenuBar, window, cx| {
                this.menu_bar.update(cx, |menu_bar, cx| menu_bar.toggle(window, cx));
            }))
            .on_action(|_: &ShowAbout, window, cx| about_dialog::open(window, cx))
            .on_action(cx.listener(|this, _: &ShowProperties, _, cx| {
                this.open_page(Page::Properties, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowAttributes, _, cx| {
                this.open_page(Page::Attributes, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowDates, _, cx| {
                this.open_page(Page::Dates, cx);
            }))
            .child(self.menu_bar.clone())
            .child(
                div().flex_1().min_h_0().pt_1().pb_2().child(
                    h_resizable("panels")
                        .on_resize(move |panels, _, cx| {
                            if let Some(width) = panels.read(cx).sizes().first().copied() {
                                this.update(cx, |this, _| this.settings.panel_width = width.into())
                                    .ok();
                            }
                        })
                        .child(
                            resizable_panel()
                                .size(px(self.settings.panel_width))
                                .size_range(PANEL_WIDTHS.0..PANEL_WIDTHS.1)
                                .fixed()
                                .child(
                                    div()
                                        .size_full()
                                        .pl(GAP)
                                        .pr(GAP / 2.)
                                        .child(self.browser.clone()),
                                ),
                        )
                        .child(
                            resizable_panel().child(
                                div()
                                    .size_full()
                                    .pl(GAP / 2.)
                                    .pr(GAP)
                                    .child(self.render_pages(look, window, cx)),
                            ),
                        ),
                ),
            )
            .child(
                div().flex_none().px(GAP).pb_2().child(
                    div()
                        .id("status")
                        .h_6()
                        .line_height(px(23.))
                        .px(px(9.))
                        .rounded(look::RADIUS)
                        .shadow(look.status())
                        .truncate()
                        .child(self.status(cx)),
                ),
            )
    }
}

/// Puts text on the clipboard.
fn copy(text: String, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

#[cfg(test)]
#[path = "tests/main_window_tests.rs"]
mod tests;
