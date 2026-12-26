//! The left panel: the drive picker and the tree of folders and files.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use filnfol_core::{drives, listing, listing::SortOrder};
use gpui_kit::component::list::ListItem;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::tree::{TreeEntry, TreeEvent, TreeState, tree};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, IndexPath, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Entity, EventEmitter, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, ParentElement as _, Render,
    ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    TestSupportExt as _, WeakEntity, Window, actions, div, rems,
};

use crate::drive_picker::DriveChoice;
use crate::errors;
use crate::folder_tree::{FolderTree, NodeId};
use crate::selection::Selection;
use crate::strings;

/// How long a folder may take to read before the tree says that it is loading.
const SLOW_READ: Duration = Duration::from_millis(200);

/// How long after a typed letter the next one still belongs to the same name.
const TYPING_PAUSE: Duration = Duration::from_secs(1);

/// Where the tree's own keys apply. `Tree` is the context of the tree component.
const KEY_CONTEXT: &str = "Browser > Tree";

actions!(
    browser,
    [
        /// Selects the item above, but does not go around from the first to the last.
        SelectAbove,
        /// Selects the item below, but does not go around from the last to the first.
        SelectBelow,
        /// Selects the first item.
        SelectFirst,
        /// Selects the last item.
        SelectLast,
        /// Moves the selection up by one page.
        SelectPageUp,
        /// Moves the selection down by one page.
        SelectPageDown,
        /// Opens the selected folder, or goes to its first item if it is open.
        OpenOrEnter,
        /// Closes the selected folder, or goes to the folder around the selected item.
        CloseOrLeave,
        /// Opens or closes the selected folder.
        ToggleOpen,
    ]
);

/// Sets the keys of the tree. Must run after the component library is initialized, because the
/// keys bound last win.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectAbove, Some(KEY_CONTEXT)),
        KeyBinding::new("down", SelectBelow, Some(KEY_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(KEY_CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(KEY_CONTEXT)),
        KeyBinding::new("pageup", SelectPageUp, Some(KEY_CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(KEY_CONTEXT)),
        KeyBinding::new("right", OpenOrEnter, Some(KEY_CONTEXT)),
        KeyBinding::new("left", CloseOrLeave, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", ToggleOpen, Some(KEY_CONTEXT)),
    ]);
}

/// What the browser tells the window.
#[derive(Clone, Debug, PartialEq)]
pub enum BrowserEvent {
    /// Something else is selected, or the same thing should be read again.
    Selected(Selection),
    /// The name or kind of the current drive is known now.
    DriveNamed,
}

/// The drive picker and the tree.
pub struct Browser {
    /// The drive shown in the tree.
    drive: char,
    /// All drives.
    drives: Vec<DriveChoice>,
    /// State of the drive picker.
    picker: Entity<SelectState<Vec<DriveChoice>>>,
    /// The drive last selected in the picker by this code, with its place in the list.
    picked: Option<(IndexPath, DriveChoice)>,
    /// What has been read from the drive.
    folders: FolderTree,
    /// State of the tree component, which shows `folders`.
    tree: Entity<TreeState>,
    /// The selected folder or file; `None` when the drive itself is selected.
    selected: Option<NodeId>,
    /// Order of the items in each folder.
    order: SortOrder,
    /// Letters typed to find a name, and when the last one was typed.
    typed: Option<(String, Instant)>,
    /// Keeps the event handlers alive.
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<BrowserEvent> for Browser {}

impl Browser {
    /// A browser that starts with `drive` and reads its root folder.
    pub fn new(drive: char, order: SortOrder, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let picker = cx.new(|cx| SelectState::new(Vec::new(), None, window, cx));
        let tree = cx.new(|cx| TreeState::new(cx));
        let subscriptions = vec![
            cx.subscribe_in(&picker, window, |this, _, event, window, cx| {
                if let SelectEvent::Confirm(Some(letter)) = event {
                    this.open_drive(*letter, cx);
                    this.focus_tree(window, cx);
                }
            }),
            cx.subscribe(&tree, |this, _, event, cx| match event {
                TreeEvent::Expanded(id) => this.read_open_folders(&id.clone(), cx),
                TreeEvent::Collapsed(id) => this.select_if_hidden_by(&id.clone(), cx),
            }),
            // The tree has no event for a new selection, so look at it after every change.
            cx.observe(&tree, |this, _, cx| this.follow_selection(cx)),
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.update_drives(false, window, cx);
                }
            }),
        ];
        let mut this = Self {
            drive,
            drives: Vec::new(),
            picker,
            picked: None,
            folders: FolderTree::new(drives::root(drive)),
            tree,
            selected: None,
            order,
            typed: None,
            _subscriptions: subscriptions,
        };
        this.update_drives(true, window, cx);
        this.read_open_folders(&this.folders.root().clone(), cx);
        this
    }

    /// What is selected.
    pub fn selection(&self) -> Selection {
        let item = self.selected.as_ref().and_then(|id| {
            let path = self.folders.path(id)?.to_path_buf();
            Some(Selection::Item { path, is_folder: self.folders.is_folder(id) })
        });
        item.unwrap_or(Selection::Drive(self.drive))
    }

    /// The current drive as listed in the picker.
    pub fn drive(&self) -> DriveChoice {
        self.drives
            .iter()
            .find(|drive| drive.letter() == self.drive)
            .cloned()
            .unwrap_or_else(|| DriveChoice::new(self.drive))
    }

    /// Moves the keyboard focus to the tree.
    pub fn focus_tree(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.tree.update(cx, |tree, cx| tree.focus(window, cx));
    }

    /// Shows another drive, or the same one from the start.
    fn open_drive(&mut self, letter: char, cx: &mut Context<Self>) {
        self.open_root(letter, drives::root(letter), cx);
    }

    /// Shows what is in `root`, which is the root folder of the drive except in tests.
    pub(crate) fn open_root(&mut self, letter: char, root: PathBuf, cx: &mut Context<Self>) {
        self.drive = letter;
        self.folders.reset(root);
        self.selected = None;
        self.show_folders(cx);
        self.tree.update(cx, |tree, _| tree.scroll_to_item(0, ScrollStrategy::Top));
        self.read_open_folders(&self.folders.root().clone(), cx);
        cx.emit(BrowserEvent::Selected(Selection::Drive(letter)));
    }

    /// Selects the drive itself instead of something on it.
    pub fn select_drive(&mut self, cx: &mut Context<Self>) {
        self.selected = None;
        self.tree.update(cx, |tree, cx| tree.set_selected_index(None, cx));
        cx.emit(BrowserEvent::Selected(Selection::Drive(self.drive)));
    }

    /// Changes the order of the items and reads the open folders again.
    pub fn set_order(&mut self, order: SortOrder, cx: &mut Context<Self>) {
        self.order = order;
        self.read_open_folders(&self.folders.root().clone(), cx);
    }

    /// Reads drives, open folders and the selected item again.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.update_drives(true, window, cx);
        self.read_open_folders(&self.folders.root().clone(), cx);
        cx.emit(BrowserEvent::Selected(self.selection()));
    }

    /// Looks for added and removed drives, and asks new ones, or all, for their name and kind.
    fn update_drives(&mut self, ask_all: bool, window: &mut Window, cx: &mut Context<Self>) {
        let letters = drives::letters();
        let known = std::mem::take(&mut self.drives);
        if !ask_all && known.iter().map(DriveChoice::letter).eq(letters.iter().copied()) {
            self.drives = known;
            return;
        }
        for letter in letters.iter().copied() {
            let before = known.iter().find(|drive| drive.letter() == letter);
            if ask_all || before.is_none() {
                self.ask_drive(letter, window, cx);
            }
            self.drives.push(before.cloned().unwrap_or_else(|| DriveChoice::new(letter)));
        }
        if !letters.contains(&self.drive)
            && let Some(first) = letters.first()
        {
            self.open_drive(*first, cx);
        }
        self.show_drives(window, cx);
    }

    /// Asks a drive for its name and kind in the background.
    fn ask_drive(&self, letter: char, window: &mut Window, cx: &mut Context<Self>) {
        let summary = cx.background_spawn(async move { drives::summary(letter) });
        cx.spawn_in(window, async move |this, cx| {
            let summary = summary.await;
            this.update_in(cx, |this, window, cx| {
                if let Some(drive) = this.drives.iter_mut().find(|drive| drive.letter() == letter) {
                    drive.set_summary(summary);
                    this.show_drives(window, cx);
                    if letter == this.drive {
                        cx.emit(BrowserEvent::DriveNamed);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Gives the drives to the picker.
    fn show_drives(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let drives = self.drives.clone();
        let current = drives.iter().position(|drive| drive.letter() == self.drive);
        let current = current.map(|ix| (IndexPath::default().row(ix), drives[ix].clone()));
        let is_new = current != self.picked;
        self.picker.update(cx, |picker, cx| {
            picker.set_items(drives, window, cx);
            // This also moves the highlight, which the user may be using at the moment.
            if is_new {
                picker.set_selected_index(current.as_ref().map(|(ix, _)| *ix), window, cx);
            }
        });
        self.picked = current;
        cx.notify();
    }

    /// Reads a folder and the open folders in it.
    fn read_open_folders(&mut self, folder: &NodeId, cx: &mut Context<Self>) {
        for folder in self.folders.open_folders(folder) {
            self.read_folder(folder, cx);
        }
    }

    /// Reads one folder in the background and then shows it.
    fn read_folder(&mut self, folder: NodeId, cx: &mut Context<Self>) {
        let Some(path) = self.folders.path(&folder).map(ToOwned::to_owned) else {
            return;
        };
        let order = self.order;
        let read = self.folders.start_read(&folder);

        let entries = cx.background_spawn(async move { listing::list(&path, order) });
        cx.spawn({
            let folder = folder.clone();
            async move |this, cx| {
                let entries = entries.await.map_err(|error| errors::message(&error));
                this.update(cx, |this, cx| {
                    if this.folders.finish_read(&folder, read, entries) {
                        this.show_folders(cx);
                    }
                })
                .ok();
            }
        })
        .detach();

        let pause = cx.background_executor().timer(SLOW_READ);
        cx.spawn(async move |this, cx| {
            pause.await;
            this.update(cx, |this, cx| {
                if this.folders.mark_slow(&folder, read) {
                    this.show_folders(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Gives the folders to the tree, which forgets its selection then, and selects again.
    ///
    /// If the selected item is gone, the closest folder around it is selected.
    fn show_folders(&mut self, cx: &mut Context<Self>) {
        let rows = self.folders.rows();
        let gone = self.selected.clone().filter(|id| self.folders.path(id).is_none());
        if let Some(gone) = gone {
            self.selected = self.folders.nearest(std::path::Path::new(gone.as_ref()));
            cx.emit(BrowserEvent::Selected(self.selection()));
        }
        let selected = self.selected.clone();
        self.tree.update(cx, |tree, cx| {
            tree.set_items(rows, cx);
            let ix = selected.and_then(|id| tree.index_of(&id));
            tree.set_selected_index(ix, cx);
        });
    }

    /// Takes over a selection made in the tree.
    fn follow_selection(&mut self, cx: &mut Context<Self>) {
        let selected = self.tree.read(cx).selected_item().map(|row| row.id.clone());
        if selected.is_some() && selected != self.selected {
            self.selected = selected;
            cx.emit(BrowserEvent::Selected(self.selection()));
        }
    }

    /// Selects an item and scrolls to it.
    fn select(&mut self, id: &NodeId, cx: &mut Context<Self>) {
        self.tree.update(cx, |tree, cx| {
            if let Some(ix) = tree.index_of(id) {
                tree.set_selected_index(Some(ix), cx);
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    /// Selects a folder if closing it hides the selected item.
    fn select_if_hidden_by(&mut self, folder: &NodeId, cx: &mut Context<Self>) {
        if self.selected.as_ref().is_some_and(|id| self.folders.is_inside(id, folder)) {
            self.select(folder, cx);
        }
    }

    /// Opens or closes a folder without selecting it.
    fn toggle_folder(&mut self, folder: &NodeId, cx: &mut Context<Self>) {
        let open = !self.folders.is_open(folder);
        self.folders.set_open(folder, open);
        if !open && self.selected.as_ref().is_some_and(|id| self.folders.is_inside(id, folder)) {
            self.selected = Some(folder.clone());
            cx.emit(BrowserEvent::Selected(self.selection()));
        }
        self.show_folders(cx);
        if open {
            self.read_open_folders(folder, cx);
        }
    }

    /// Selects the row closest to `target` that is an item, looking towards `step` first.
    fn select_row(&mut self, target: usize, step: isize, cx: &mut Context<Self>) {
        self.tree.update(cx, |tree, cx| {
            let is_item = |ix: &usize| tree.entry(*ix).is_some_and(|entry| !entry.is_disabled());
            let count = (0..).take_while(|ix| tree.entry(*ix).is_some()).count();
            let target = target.min(count.saturating_sub(1));
            let mut ahead = target..count;
            let mut back = (0..=target).rev();
            let found = if step > 0 {
                ahead.find(is_item).or_else(|| back.find(is_item))
            } else {
                back.find(is_item).or_else(|| ahead.find(is_item))
            };
            if let Some(ix) = found {
                tree.set_selected_index(Some(ix), cx);
                tree.scroll_to_item(ix, ScrollStrategy::Nearest);
            }
        });
    }

    /// Number of rows that fit in the panel.
    fn rows_per_page(&self, cx: &App) -> usize {
        let tree = self.tree.read(cx);
        let count = (0..).take_while(|ix| tree.entry(*ix).is_some()).count();
        let sizes = tree.scroll_handle().0.borrow().last_item_size;
        sizes
            .filter(|sizes| sizes.contents.height > sizes.item.height)
            .map_or(count, |sizes| {
                (count as f32 * (sizes.item.height / sizes.contents.height)) as usize
            })
            .max(1)
    }

    /// Index of the selected row.
    fn selected_row(&self, cx: &App) -> Option<usize> {
        self.tree.read(cx).selected_index()
    }

    /// Selects the item above, or stays at the first one.
    fn on_select_above(&mut self, _: &SelectAbove, _: &mut Window, cx: &mut Context<Self>) {
        let row = self.selected_row(cx).unwrap_or(0);
        self.select_row(row.saturating_sub(1), -1, cx);
    }

    /// Selects the item below, or stays at the last one.
    fn on_select_below(&mut self, _: &SelectBelow, _: &mut Window, cx: &mut Context<Self>) {
        let next = self.selected_row(cx).map_or(0, |ix| ix + 1);
        self.select_row(next, 1, cx);
    }

    /// Selects the first item.
    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.select_row(0, 1, cx);
    }

    /// Selects the last item.
    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.select_row(usize::MAX, -1, cx);
    }

    /// Moves the selection up by one page.
    fn on_page_up(&mut self, _: &SelectPageUp, _: &mut Window, cx: &mut Context<Self>) {
        let page = self.rows_per_page(cx);
        let row = self.selected_row(cx).unwrap_or(0);
        self.select_row(row.saturating_sub(page), -1, cx);
    }

    /// Moves the selection down by one page.
    fn on_page_down(&mut self, _: &SelectPageDown, _: &mut Window, cx: &mut Context<Self>) {
        let page = self.rows_per_page(cx);
        let row = self.selected_row(cx).unwrap_or(0);
        self.select_row(row.saturating_add(page), 1, cx);
    }

    /// Opens the selected folder, or goes to its first item if it is open.
    fn on_open_or_enter(&mut self, _: &OpenOrEnter, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone().filter(|id| self.folders.is_folder(id)) else {
            return;
        };
        if !self.folders.is_open(&id) {
            self.toggle_folder(&id, cx);
        } else if let Some(child) = self.folders.first_child(&id).cloned() {
            self.select(&child, cx);
        }
    }

    /// Closes the selected folder, or goes to the folder around the selected item.
    fn on_close_or_leave(&mut self, _: &CloseOrLeave, _: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if self.folders.is_open(&id) {
            self.toggle_folder(&id, cx);
        } else if let Some(parent) = self.folders.parent_folder(&id).cloned() {
            self.select(&parent, cx);
        }
    }

    /// Opens or closes the selected folder.
    fn on_toggle_open(&mut self, _: &ToggleOpen, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.selected.clone().filter(|id| self.folders.is_folder(id)) {
            self.toggle_folder(&id, cx);
        }
    }

    /// Jumps to the next name that starts with the typed letters.
    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        let Some(letter) = keystroke.key_char.as_ref().filter(|text| {
            !text.chars().any(char::is_control)
                && !(modifiers.control ^ modifiers.alt)
                && !modifiers.platform
        }) else {
            return;
        };
        let now = Instant::now();
        let mut typed = match self.typed.take() {
            Some((typed, at)) if now.duration_since(at) < TYPING_PAUSE => typed,
            _ => String::new(),
        };
        typed.push_str(&letter.to_lowercase());
        self.find_name(&typed, cx);
        self.typed = Some((typed, now));
        cx.stop_propagation();
    }

    /// Selects the next visible item whose name starts with `typed`, going around at the end.
    ///
    /// The same letter typed several times goes through the names that start with it.
    fn find_name(&mut self, typed: &str, cx: &mut Context<Self>) {
        let mut letters = typed.chars();
        let first = letters.next();
        let is_repeated = letters.all(|letter| Some(letter) == first);
        let prefix: String = if is_repeated { first.into_iter().collect() } else { typed.into() };

        let tree = self.tree.read(cx);
        let entries: Vec<&TreeEntry> = (0..).map_while(|ix| tree.entry(ix)).collect();
        let start = tree.selected_index().map_or(0, |ix| ix + usize::from(is_repeated));
        let found = (0..entries.len()).map(|step| (start + step) % entries.len()).find(|ix| {
            let entry = entries[*ix];
            !entry.is_disabled() && entry.item().label.to_lowercase().starts_with(&prefix)
        });
        if let Some(ix) = found {
            self.select_row(ix, 1, cx);
        }
    }

    /// One row of the tree.
    fn render_row(browser: &WeakEntity<Self>, entry: &TreeEntry, cx: &App) -> ListItem {
        let id = entry.item().id.clone();
        let label = entry.item().label.clone();
        let is_folder = entry.is_folder();
        let indent = rems(entry.depth() as f32);

        let arrow = div().id("arrow").test_support().flex_none().size_4().when(is_folder, |this| {
            let browser = browser.clone();
            let id = id.clone();
            this.child(
                Icon::new(if entry.is_expanded() {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .small()
                .text_color(cx.theme().muted_foreground),
            )
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                browser.update(cx, |this, cx| this.toggle_folder(&id, cx)).ok();
            })
        });
        let icon = (!entry.is_disabled()).then(|| {
            let (name, color) = match (is_folder, entry.is_expanded()) {
                (true, true) => (IconName::FolderOpen, cx.theme().yellow),
                (true, false) => (IconName::Folder, cx.theme().yellow),
                (false, _) => (IconName::File, cx.theme().muted_foreground),
            };
            Icon::new(name).small().text_color(color)
        });

        let browser = browser.clone();
        ListItem::new(id.clone())
            .h_6()
            .py_0()
            .px_1()
            .mr_2()
            .text_sm()
            .rounded(cx.theme().radius)
            .child(
                h_flex()
                    .pl(indent)
                    .gap_1()
                    .child(arrow)
                    .children(icon)
                    .child(div().min_w_0().truncate().child(label)),
            )
            .on_click(move |event: &ClickEvent, _, cx| {
                // The tree would also open or close the folder. Leave that to the second click.
                if event.click_count() % 2 == 1 {
                    cx.stop_propagation();
                    browser.update(cx, |this, cx| this.select(&id, cx)).ok();
                }
            })
    }
}

impl Render for Browser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The tree is no tab stop by itself. While it has the focus it must not be one, or
        // Shift+Tab could not leave it.
        let tree_focus = self.tree.focus_handle(cx);
        let is_tab_stop = !tree_focus.is_focused(window);
        let browser = cx.weak_entity();
        v_flex()
            .size_full()
            .bg(cx.theme().sidebar)
            .child(
                div().p_2().child(
                    Select::new(&self.picker)
                        .id("drives")
                        .accessibility_label(strings::browser::DRIVE_PICKER)
                        .placeholder(SharedString::from(format!("{}:", self.drive)))
                        .w_full(),
                ),
            )
            .child(
                div()
                    .id("browser-tree")
                    .track_focus(&tree_focus.tab_stop(is_tab_stop))
                    .key_context("Browser")
                    .flex_1()
                    .min_h_0()
                    .pl_2()
                    .pb_2()
                    .on_action(cx.listener(Self::on_select_above))
                    .on_action(cx.listener(Self::on_select_below))
                    .on_action(cx.listener(Self::on_select_first))
                    .on_action(cx.listener(Self::on_select_last))
                    .on_action(cx.listener(Self::on_page_up))
                    .on_action(cx.listener(Self::on_page_down))
                    .on_action(cx.listener(Self::on_open_or_enter))
                    .on_action(cx.listener(Self::on_close_or_leave))
                    .on_action(cx.listener(Self::on_toggle_open))
                    .on_key_down(cx.listener(Self::on_key_down))
                    .child(tree(&self.tree, move |_, entry, _, _, cx| {
                        Self::render_row(&browser, entry, cx)
                    })),
            )
    }
}
