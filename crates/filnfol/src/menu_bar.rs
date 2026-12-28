//! The menu bar and its menus.
//!
//! Our own instead of the one of the component library, which has a fixed look. It supports what
//! the app needs: actions, separators, and one level of submenus.

use gpui_kit::accesskit::Toggled;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Action, AnyElement, Context, Div, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, Keystroke, MouseButton, OwnedMenu, OwnedMenuItem, ParentElement as _,
    PathBuilder, Pixels, Render, Role, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, canvas, deferred, div, point, px,
};

use crate::look::{self, Look};

/// Height of the bar.
const BAR_HEIGHT: Pixels = px(32.);

/// Height of a title in the bar.
const TITLE_HEIGHT: Pixels = px(24.);

/// Height of an item in a menu.
const ITEM_HEIGHT: Pixels = px(26.);

/// Space around the items of a menu.
const MENU_PADDING: Pixels = px(4.);

/// Narrowest menu.
const MENU_WIDTH: Pixels = px(226.);

/// Narrowest submenu.
const SUBMENU_WIDTH: Pixels = px(170.);

/// The menu that is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OpenMenu {
    /// Its place in the bar.
    menu: usize,
    /// The highlighted item.
    item: Option<usize>,
    /// Whether that item is a submenu that is open, and then the highlighted item in it.
    submenu: Option<Option<usize>>,
}

impl OpenMenu {
    /// A menu with this item highlighted.
    fn new(menu: usize, item: Option<usize>) -> Self {
        Self { menu, item, submenu: None }
    }
}

/// The menu bar.
pub struct MenuBar {
    /// The menus.
    menus: Vec<OwnedMenu>,
    /// The open menu.
    open: Option<OpenMenu>,
    /// Has the focus while a menu is open.
    focus: FocusHandle,
    /// What had the focus before.
    interrupted: Option<FocusHandle>,
}

impl MenuBar {
    /// A bar with these menus.
    pub fn new(menus: Vec<OwnedMenu>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |this, _, cx| {
            // The focus is already somewhere else and should stay there.
            this.open = None;
            this.interrupted = None;
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.close(window, cx);
            }
        })
        .detach();
        Self { menus, open: None, focus, interrupted: None }
    }

    /// Replaces the menus, for example after a check mark changed.
    pub fn set_menus(&mut self, menus: Vec<OwnedMenu>, cx: &mut Context<Self>) {
        self.menus = menus;
        cx.notify();
    }

    /// Opens the first menu, or closes the open one.
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_some() {
            self.close(window, cx);
        } else {
            self.show_first_item(0, window, cx);
        }
    }

    /// Whether `focus` will be focused again when the open menu closes.
    pub fn has_interrupted(&self, focus: &FocusHandle) -> bool {
        self.interrupted.as_ref() == Some(focus)
    }

    /// The name of the highlighted item, or of the open menu if no item is highlighted.
    pub fn highlighted_name(&self) -> Option<SharedString> {
        let open = self.open?;
        let menu = &self.menus[open.menu];
        let inner = open.submenu.flatten().zip(self.submenu_items(open));
        let item = match inner {
            Some((item, items)) => items.get(item),
            None => open.item.and_then(|item| menu.items.get(item)),
        };
        Some(match item {
            Some(OwnedMenuItem::Action { name, .. }) => name.clone().into(),
            Some(OwnedMenuItem::Submenu(submenu)) => submenu.name.clone(),
            _ => menu.name.clone(),
        })
    }

    /// Opens a menu or changes what is highlighted.
    fn show(&mut self, open: OpenMenu, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.is_none() {
            self.interrupted = window.focused(cx);
            self.focus.focus(window, cx);
        }
        self.open = Some(open);
        cx.notify();
    }

    /// Opens a menu with its first item highlighted, as the keyboard does.
    fn show_first_item(&mut self, menu: usize, window: &mut Window, cx: &mut Context<Self>) {
        let item = step(&self.menus[menu].items, None, 1);
        self.show(OpenMenu::new(menu, item), window, cx);
    }

    /// Closes the open menu and gives the focus back.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            if let Some(focus) = self.interrupted.take() {
                focus.focus(window, cx);
            }
            cx.notify();
        }
    }

    /// Closes the menu and runs a command.
    fn run(&mut self, action: Box<dyn Action>, window: &mut Window, cx: &mut Context<Self>) {
        // The focus goes back first, so that the command reaches the window and not the menu.
        self.close(window, cx);
        window.dispatch_action(action, cx);
    }

    /// The items of the submenu at `open.item`.
    fn submenu_items(&self, open: OpenMenu) -> Option<&[OwnedMenuItem]> {
        match self.menus[open.menu].items.get(open.item?)? {
            OwnedMenuItem::Submenu(submenu) => Some(&submenu.items),
            _ => None,
        }
    }

    /// Operates the open menu with the keyboard.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open else {
            return;
        };
        if event.keystroke.modifiers.modified() {
            return;
        }
        let items = &self.menus[open.menu].items;
        let submenu_items = self.submenu_items(open);
        // The highlighted item in the submenu, if the keys go there.
        let inner = open.submenu.flatten().zip(submenu_items);
        let next = match event.keystroke.key.as_str() {
            key @ ("up" | "down") => {
                let direction = if key == "up" { -1 } else { 1 };
                match inner {
                    Some((item, items)) => {
                        OpenMenu { submenu: Some(step(items, Some(item), direction)), ..open }
                    }
                    None => OpenMenu::new(open.menu, step(items, open.item, direction)),
                }
            }
            "left" | "escape" if inner.is_some() => OpenMenu { submenu: None, ..open },
            "right" | "enter" | "space" if inner.is_none() && submenu_items.is_some() => {
                let first = submenu_items.and_then(|items| step(items, None, 1));
                OpenMenu { submenu: Some(first), ..open }
            }
            key @ ("left" | "right") => {
                let count = self.menus.len();
                let step = if key == "left" { count - 1 } else { 1 };
                cx.stop_propagation();
                self.show_first_item((open.menu + step) % count, window, cx);
                return;
            }
            "enter" | "space" => {
                let item = match inner {
                    Some((item, items)) => items.get(item),
                    None => open.item.and_then(|item| items.get(item)),
                };
                cx.stop_propagation();
                if let Some(OwnedMenuItem::Action { action, .. }) = item {
                    self.run(action.boxed_clone(), window, cx);
                }
                return;
            }
            "escape" => {
                cx.stop_propagation();
                self.close(window, cx);
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        self.show(next, window, cx);
    }

    /// Highlights the item below the mouse pointer and opens it if it is a submenu.
    fn on_hover_item(
        &mut self,
        item: usize,
        is_hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.open else {
            return;
        };
        if is_hovered {
            let next = OpenMenu::new(open.menu, Some(item));
            let submenu = match (self.submenu_items(next), open.submenu) {
                (None, _) => None,
                (Some(_), Some(inner)) if open.item == Some(item) => Some(inner),
                (Some(_), _) => Some(None),
            };
            self.show(OpenMenu { submenu, ..next }, window, cx);
        } else if open.item == Some(item)
            && open.submenu.is_none()
            && !window.last_input_was_keyboard()
        {
            self.show(OpenMenu::new(open.menu, None), window, cx);
        }
    }

    /// Highlights the item of the submenu below the mouse pointer.
    fn on_hover_submenu_item(
        &mut self,
        item: usize,
        is_hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.open.filter(|open| open.submenu.is_some()) else {
            return;
        };
        if is_hovered {
            self.show(OpenMenu { submenu: Some(Some(item)), ..open }, window, cx);
        } else if open.submenu == Some(Some(item)) && !window.last_input_was_keyboard() {
            self.show(OpenMenu { submenu: Some(None), ..open }, window, cx);
        }
    }

    /// A title in the bar, with its menu if that is open.
    fn render_title(&self, ix: usize, look: Look, window: &Window, cx: &Context<Self>) -> Div {
        let open = self.open.filter(|open| open.menu == ix);
        let name = self.menus[ix].name.clone();
        let title = gpui_kit::base::Button::new(("menu", ix))
            .role(Role::MenuItem)
            .accessibility_label(name.clone())
            .h(TITLE_HEIGHT)
            .px_2()
            .rounded(look::RADIUS)
            .when(open.is_some(), |this| this.bg(look.selection).text_color(look.selection_ink))
            .focus_visible(|style| style.shadow(look.focused(Vec::new())))
            .child(name)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    // The focus moves only when a menu opens, and only to the menu.
                    window.prevent_default();
                    cx.stop_propagation();
                    if this.open.is_some_and(|open| open.menu == ix) {
                        this.close(window, cx);
                    } else {
                        this.show(OpenMenu::new(ix, None), window, cx);
                    }
                }),
            )
            .on_hover(cx.listener(move |this, is_hovered, window, cx| {
                if *is_hovered && this.open.is_some_and(|open| open.menu != ix) {
                    this.show(OpenMenu::new(ix, None), window, cx);
                }
            }))
            .on_click(cx.listener(move |this, event: &gpui_kit::ClickEvent, window, cx| {
                // The mouse has already opened the menu when it was pressed.
                if event.is_keyboard() {
                    this.show_first_item(ix, window, cx);
                }
            }));
        div().relative().child(title).children(open.map(|open| {
            let menu = self.render_menu(open, look, window, cx);
            deferred(div().absolute().top(TITLE_HEIGHT).left_0().child(menu)).with_priority(1)
        }))
    }

    /// The open menu.
    fn render_menu(
        &self,
        open: OpenMenu,
        look: Look,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let menu = &self.menus[open.menu];
        let rows = menu.items.iter().enumerate().map(|(ix, item)| {
            let is_highlighted = open.item == Some(ix);
            let Some(row) = render_item(ix, item, is_highlighted, look, window) else {
                return look.separator().into_any_element();
            };
            let row = row.on_hover(cx.listener(move |this, is_hovered, window, cx| {
                this.on_hover_item(ix, *is_hovered, window, cx);
            }));
            let row = match item {
                OwnedMenuItem::Submenu(submenu) if is_highlighted && open.submenu.is_some() => {
                    let submenu =
                        self.render_submenu(submenu, open.submenu.flatten(), look, window, cx);
                    // Its first item lines up with this one.
                    row.child(div().absolute().left_full().top(-MENU_PADDING).child(submenu))
                }
                _ => self.on_choose(row, item, cx),
            };
            row.into_any_element()
        });
        surface("popup-menu", menu.name.clone(), look)
            .min_w(MENU_WIDTH)
            .children(rows)
            .test_support()
    }

    /// The open submenu.
    fn render_submenu(
        &self,
        submenu: &OwnedMenu,
        highlighted: Option<usize>,
        look: Look,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let rows = submenu.items.iter().enumerate().map(|(ix, item)| -> AnyElement {
            let Some(row) = render_item(ix, item, highlighted == Some(ix), look, window) else {
                return look.separator().into_any_element();
            };
            let row = row.on_hover(cx.listener(move |this, is_hovered, window, cx| {
                this.on_hover_submenu_item(ix, *is_hovered, window, cx);
            }));
            self.on_choose(row, item, cx).into_any_element()
        });
        // The text color of the highlighted row around it must not come through.
        surface("submenu", submenu.name.clone(), look)
            .min_w(SUBMENU_WIDTH)
            .children(rows)
            .test_support()
    }

    /// Runs the command of `item` when `row` is clicked.
    fn on_choose(
        &self,
        row: Stateful<Div>,
        item: &OwnedMenuItem,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let OwnedMenuItem::Action { action, .. } = item else {
            return row;
        };
        let action = action.boxed_clone();
        row.on_click(cx.listener(move |this, _, window, cx| {
            this.run(action.boxed_clone(), window, cx);
        }))
    }
}

impl Render for MenuBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::new(window, cx);
        let close = cx.listener(|this, _, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            this.close(window, cx);
        });
        let titles = (0..self.menus.len()).map(|ix| self.render_title(ix, look, window, cx));
        h_flex()
            .id("menu-bar")
            .test_support()
            .role(Role::MenuBar)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .flex_none()
            .w_full()
            .h(BAR_HEIGHT)
            .px_1()
            .gap_0p5()
            .children(titles)
            .when(self.open.is_some(), |this| {
                // A click outside the menu only closes it. The titles stay above this.
                let size = window.viewport_size();
                this.child(
                    deferred(
                        div()
                            .id("menu-backdrop")
                            .absolute()
                            .top(BAR_HEIGHT)
                            .left_0()
                            .w(size.width)
                            .h(size.height - BAR_HEIGHT)
                            .occlude()
                            .on_any_mouse_down(close),
                    )
                    .with_priority(0),
                )
            })
    }
}

/// The next item from `from` in `direction` that can be highlighted, going around at the ends.
fn step(items: &[OwnedMenuItem], from: Option<usize>, direction: isize) -> Option<usize> {
    let count = items.len();
    let start = match (from, direction) {
        (Some(from), _) => from,
        (None, 1) => count.checked_sub(1)?,
        (None, _) => 0,
    };
    (1..=count)
        .map(|distance| {
            let distance = distance as isize * direction;
            (start as isize + distance).rem_euclid(count as isize) as usize
        })
        .find(|ix| !matches!(items[*ix], OwnedMenuItem::Separator))
}

/// The surface of a menu, without its items.
fn surface(id: &'static str, name: SharedString, look: Look) -> Stateful<Div> {
    v_flex()
        .id(id)
        .role(Role::Menu)
        .aria_label(name)
        .occlude()
        .on_any_mouse_down(|_, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
        })
        .p(MENU_PADDING)
        .bg(look.face)
        .text_color(look.ink)
        .rounded(look::RADIUS)
        .shadow(look.floating())
}

/// A row for an item: check mark, name, and shortcut or arrow. `None` for a separator.
fn render_item(
    ix: usize,
    item: &OwnedMenuItem,
    is_highlighted: bool,
    look: Look,
    window: &Window,
) -> Option<Stateful<Div>> {
    let (name, shortcut, is_checked, is_submenu) = match item {
        OwnedMenuItem::Action { name, action, checked, .. } => {
            (name.clone().into(), shortcut(action.as_ref(), window), *checked, false)
        }
        OwnedMenuItem::Submenu(submenu) => (submenu.name.clone(), None, false, true),
        OwnedMenuItem::Separator | OwnedMenuItem::SystemMenu(_) => return None,
    };
    let ink = if is_highlighted { look.selection_ink } else { look.ink };
    let row = h_flex()
        .id(ix)
        .role(Role::MenuItem)
        .aria_label(name.clone())
        .aria_selected(is_highlighted)
        .when(is_checked, |this| this.aria_toggled(Toggled::True))
        .relative()
        .h(ITEM_HEIGHT)
        .pl(px(30.))
        .pr_3()
        .gap_6()
        .justify_between()
        .whitespace_nowrap()
        .rounded(look::RADIUS)
        .text_color(ink)
        .when(is_highlighted, |this| this.bg(look.selection))
        .when(is_checked, |this| {
            let mark = Icon::new(IconName::Check).xsmall().text_color(ink);
            this.child(div().absolute().left(px(9.)).child(mark))
        })
        .child(name)
        .children(shortcut)
        .when(is_submenu, |this| {
            let arrow = canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let (left, middle) = (bounds.left(), bounds.center().y);
                    let mut path = PathBuilder::fill();
                    path.move_to(point(left, middle - px(4.)));
                    path.line_to(point(left + px(4.), middle));
                    path.line_to(point(left, middle + px(4.)));
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink);
                    }
                },
            );
            this.child(arrow.w(px(5.)).h_3())
        });
    Some(row)
}

/// The shortcut of a command, such as `Ctrl+D`.
fn shortcut(action: &dyn Action, window: &Window) -> Option<String> {
    let binding = window.highest_precedence_binding_for_action(action)?;
    let key = binding.keystrokes().first()?;
    Some(Kbd::format(&Keystroke {
        modifiers: *key.modifiers(),
        key: key.key().into(),
        key_char: None,
    }))
}

#[cfg(test)]
#[path = "tests/menu_bar_tests.rs"]
mod tests;
