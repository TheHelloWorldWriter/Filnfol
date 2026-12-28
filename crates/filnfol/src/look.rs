//! The look of the app: colors, raised and sunken edges, and the controls drawn with them.

use gpui_kit::base::{self, Button, Checkbox};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Theme};
use gpui_kit::{
    App, Bounds, BoxShadow, Div, ElementId, Hsla, InteractiveElement as _, ParentElement as _,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, fill, hsla,
    point, px, rgb, size, transparent_black,
};

/// Size of normal text.
pub const TEXT_SIZE: Pixels = px(13.);

/// Radius of the corners of lists, frames and buttons.
pub const RADIUS: Pixels = px(3.);

/// Height of a button.
pub const BUTTON_HEIGHT: Pixels = px(28.);

/// The colors of one mode, as `0xRRGGBB`.
struct Palette {
    /// The window and everything raised from it.
    face: u32,
    /// Text.
    ink: u32,
    /// Less important text.
    dim: u32,
    /// Text of what cannot be used now.
    off: u32,
    /// Lists and other sunken surfaces.
    well: u32,
    /// Sunken fields that only show something.
    field: u32,
    /// What is selected, and what it takes in the bar of space.
    selection: u32,
    /// Links and the focus.
    mark: u32,
    /// The rest of the used space in the bar.
    bar_rest: u32,
    /// Today in the calendar.
    today: u32,
    /// The row below the mouse pointer.
    hover: u32,
    /// The lit edges.
    light: u32,
    /// The outer shaded edge of a raised surface.
    raised_outer: u32,
    /// The inner shaded edge of a raised surface.
    raised_inner: u32,
    /// The outer shaded edge of a sunken surface.
    sunken_outer: u32,
    /// The inner shaded edge of a sunken surface.
    sunken_inner: u32,
    /// Frames and separators.
    frame: u32,
    /// The lines of the tree, and the scrollbars.
    dots: u32,
    /// The title bar of an inactive window.
    title_off: u32,
    /// The text of an inactive title bar.
    title_off_ink: u32,
}

/// The one accent color, the navy of Windows 95: active title bar, selection and bar of space.
const NAVY: u32 = 0x000080;

/// Text on navy and on grey, in both modes.
const WHITE: u32 = 0xffffff;

/// Silver.
const LIGHT: Palette = Palette {
    face: 0xc8cacc,
    ink: 0x000000,
    dim: 0x33373b,
    off: 0x62666b,
    well: 0xffffff,
    field: 0xd6d8da,
    selection: NAVY,
    mark: NAVY,
    bar_rest: 0x85898d,
    today: 0x73777b,
    hover: 0xe9ebed,
    light: 0xffffff,
    raised_outer: 0x7f8387,
    raised_inner: 0xb0b3b6,
    sunken_outer: 0x85898d,
    sunken_inner: 0xd3d6d8,
    frame: 0x9a9ea2,
    dots: 0x7d8185,
    title_off: 0x73777b,
    title_off_ink: 0xffffff,
};

/// The same surfaces with the light turned down. Navy text cannot be read on them, so links and
/// the focus have the color of text.
const DARK: Palette = Palette {
    face: 0x3b3f44,
    ink: 0xf0f1f2,
    dim: 0xc3c7cb,
    off: 0x8b9097,
    well: 0x1d1f22,
    field: 0x33373b,
    selection: NAVY,
    mark: 0xf0f1f2,
    bar_rest: 0x5c6269,
    today: 0x5c6269,
    hover: 0x2a2d31,
    light: 0x565b61,
    raised_outer: 0x1c1e21,
    raised_inner: 0x303338,
    sunken_outer: 0x17191b,
    sunken_inner: 0x1a1c1f,
    frame: 0x2a2d31,
    dots: 0x6b7178,
    title_off: 0x2a2d31,
    title_off_ink: 0x9a9ea2,
};

/// The colors and lines to draw with, for one window in the current mode.
#[derive(Clone, Copy)]
pub struct Look {
    /// The window and everything raised from it.
    pub face: Hsla,
    /// Text.
    pub ink: Hsla,
    /// Less important text.
    pub dim: Hsla,
    /// Text of what cannot be used now.
    pub off: Hsla,
    /// Lists and other sunken surfaces.
    pub well: Hsla,
    /// Sunken fields that only show something.
    pub field: Hsla,
    /// What is selected.
    pub selection: Hsla,
    /// Text on `selection`.
    pub selection_ink: Hsla,
    /// What the selected item takes in the bar of space.
    pub bar: Hsla,
    /// Links and the focus.
    mark: Hsla,
    /// The rest of the used space in the bar.
    pub bar_rest: Hsla,
    /// The lines of the tree.
    pub dots: Hsla,
    /// The lit edges.
    light: Hsla,
    /// The outer shaded edge of a raised surface.
    raised_outer: Hsla,
    /// The inner shaded edge of a raised surface.
    raised_inner: Hsla,
    /// The outer shaded edge of a sunken surface.
    sunken_outer: Hsla,
    /// The inner shaded edge of a sunken surface.
    sunken_inner: Hsla,
    /// Frames and separators.
    frame: Hsla,
    /// Screen pixels in one logical pixel.
    scale: f32,
}

impl Look {
    /// The look for `window`.
    pub fn new(window: &Window, cx: &App) -> Self {
        let palette = palette(cx.theme().is_dark());
        Self {
            face: color(palette.face),
            ink: color(palette.ink),
            dim: color(palette.dim),
            off: color(palette.off),
            well: color(palette.well),
            field: color(palette.field),
            selection: color(palette.selection),
            selection_ink: color(WHITE),
            bar: color(palette.selection),
            mark: color(palette.mark),
            bar_rest: color(palette.bar_rest),
            dots: color(palette.dots),
            light: color(palette.light),
            raised_outer: color(palette.raised_outer),
            raised_inner: color(palette.raised_inner),
            sunken_outer: color(palette.sunken_outer),
            sunken_inner: color(palette.sunken_inner),
            frame: color(palette.frame),
            scale: window.scale_factor(),
        }
    }

    /// Screen pixels in the width of a line: always a whole number, so that lines stay sharp.
    pub fn line_pixels(&self) -> f32 {
        self.scale.floor().max(1.)
    }

    /// The width of a line.
    pub fn line(&self) -> Pixels {
        px(self.line_pixels() / self.scale)
    }

    /// An edge inside a surface, `x` and `y` lines wide. Negative numbers mean right and bottom.
    fn edge(&self, x: f32, y: f32, color: Hsla) -> BoxShadow {
        // Slightly more than whole pixels, because the renderer rounds down.
        let lines = |count: f32| {
            let pixels = count * self.line_pixels();
            px((pixels + 0.05 * count.signum() * f32::from(count != 0.)) / self.scale)
        };
        BoxShadow::new(lines(x), lines(y), color).inset()
    }

    /// The edges of a raised surface. Later edges cover earlier ones.
    pub fn raised(&self) -> Vec<BoxShadow> {
        vec![
            self.edge(-2., -2., self.raised_inner),
            self.edge(-1., -1., self.raised_outer),
            self.edge(1., 1., self.light),
        ]
    }

    /// The edges of a tab, which is raised but open at the bottom.
    pub fn raised_tab(&self) -> Vec<BoxShadow> {
        vec![
            self.edge(-2., 0., self.raised_inner),
            self.edge(-1., 0., self.raised_outer),
            self.edge(1., 1., self.light),
        ]
    }

    /// The edges of a tab whose right side is covered by the selected one.
    pub fn raised_tab_before(&self) -> Vec<BoxShadow> {
        vec![self.edge(1., 1., self.light)]
    }

    /// The edges of a tab whose left side is hidden behind the selected one.
    pub fn raised_tab_after(&self) -> Vec<BoxShadow> {
        vec![
            self.edge(-2., 0., self.raised_inner),
            self.edge(-1., 0., self.raised_outer),
            self.edge(0., 1., self.light),
        ]
    }

    /// The edges of a sunken surface.
    pub fn sunken(&self) -> Vec<BoxShadow> {
        vec![
            self.edge(2., 2., self.sunken_inner),
            self.edge(-1., -1., self.light),
            self.edge(1., 1., self.sunken_outer),
        ]
    }

    /// The thin edges of the status bar.
    pub fn status(&self) -> Vec<BoxShadow> {
        vec![self.edge(-1., -1., self.light), self.edge(1., 1., self.frame)]
    }

    /// The edges of a pressed button and of a field.
    pub fn pressed(&self) -> Vec<BoxShadow> {
        vec![self.edge(-1., -1., self.light), self.edge(1., 1., self.sunken_outer)]
    }

    /// `edges` with a mark for the keyboard focus.
    pub fn focused(&self, mut edges: Vec<BoxShadow>) -> Vec<BoxShadow> {
        let width = px((2. * self.line_pixels() + 0.05) / self.scale);
        edges.push(BoxShadow::new(px(0.), px(0.), self.mark).spread_radius(width).inset());
        edges
    }

    /// The edges of a menu, which floats above the window.
    pub fn floating(&self) -> Vec<BoxShadow> {
        let mut edges = self.raised();
        let shadow = BoxShadow::new(px(0.), px(5.), hsla(0., 0., 0., 0.3));
        edges.push(shadow.blur_radius(px(4.5)));
        edges
    }

    /// An etched frame.
    pub fn etched(&self) -> Div {
        // The frame's own line covers the first line of the inner highlight.
        div().bg(self.face).rounded(RADIUS).border(self.line()).border_color(self.frame).shadow(
            vec![
                BoxShadow::new(self.line(), self.line(), self.light),
                self.edge(2., 2., self.light),
            ],
        )
    }

    /// An etched line across a menu.
    pub fn separator(&self) -> Div {
        let (dark, light, line) = (self.frame, self.light, self.line());
        let lines = gpui_kit::canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let top = window.pixel_snap(bounds.center().y) - line;
                for (top, color) in [(top, dark), (top + line, light)] {
                    let origin = point(bounds.left(), top);
                    window.paint_quad(fill(
                        Bounds::new(origin, size(bounds.size.width, line)),
                        color,
                    ));
                }
            },
        );
        div().h_2().px_0p5().child(lines.size_full())
    }

    /// A push button.
    pub fn button(&self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
        let (raised, pressed) = (self.raised(), self.pressed());
        let focused = self.focused(self.raised());
        let off = self.off;
        Button::new(id)
            .flex_none()
            .h(BUTTON_HEIGHT)
            .px(px(18.))
            .text_size(TEXT_SIZE)
            .bg(self.face)
            .text_color(self.ink)
            .rounded(RADIUS)
            .shadow(raised)
            .focus_visible(|style| style.shadow(focused))
            .styles(|styles| styles.disabled(|style| style.text_color(off)))
            .active(|style| style.shadow(pressed))
            .child(label.into())
    }

    /// A check box with its label, which is also its id.
    pub fn checkbox(&self, label: &'static str, is_checked: bool, is_disabled: bool) -> Checkbox {
        let ink = if is_disabled { self.off } else { self.ink };
        let mark = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size_4()
            .bg(if is_disabled { self.face } else { self.well })
            .rounded(px(2.))
            .shadow(self.sunken())
            .children(is_checked.then(|| Icon::new(IconName::Check).size(px(12.)).text_color(ink)));
        Checkbox::new(label)
            .accessibility_label(label)
            .checked(is_checked)
            .disabled(is_disabled)
            .flex()
            .items_center()
            .gap_2()
            .rounded(RADIUS)
            .text_color(ink)
            .focus_visible(|style| style.shadow(self.focused(Vec::new())))
            .child(mark)
            .child(label)
    }
}

/// Follows the light or dark mode of Windows, and gives the component library our colors.
pub fn sync(window: Option<&mut Window>, cx: &mut App) {
    Theme::sync_system_appearance(window, cx);
    let palette = palette(cx.theme().is_dark());
    let white = color(WHITE);
    Theme::update(cx, |theme| {
        theme.font_family = "Tahoma".into();
        theme.radius = RADIUS;
        theme.radius_lg = RADIUS;
        theme.background = color(palette.face);
        theme.foreground = color(palette.ink);
        theme.muted = color(palette.hover);
        theme.muted_foreground = color(palette.dim);
        theme.border = color(palette.frame);
        theme.input = color(palette.sunken_outer);
        theme.popover = color(palette.well);
        theme.popover_foreground = color(palette.ink);
        theme.accent = color(palette.today);
        theme.accent_foreground = white;
        theme.primary = color(palette.selection);
        theme.primary_foreground = white;
        theme.secondary_hover = color(palette.hover);
        theme.ring = color(palette.mark);
        // Navy that lets a dark surface through could not be seen.
        let opacity = if theme.is_dark() { 1. } else { 0.35 };
        theme.selection = color(palette.selection).opacity(opacity);
        theme.list_hover = color(palette.hover);
        theme.scrollbar = transparent_black();
        theme.scrollbar_thumb = color(palette.dots);
        theme.scrollbar_thumb_hover = color(palette.off);
        let link = color(palette.mark);
        theme.link = link;
        theme.link_hover = link;
        theme.link_active = link;
    });
    // The calendar marks today with the color set above. Lists use this one for the highlight, and
    // it is set on its own because an update would make both the same.
    Theme::global_mut(cx).tokens.accent = color(palette.selection).into();
    // The gap between the panels is enough to show where they meet.
    base::Theme::global_mut(cx).resizable.handle = Some(transparent_black());
}

/// The color of a title bar and of its text, as `0xRRGGBB`.
pub fn title_bar(is_dark: bool, is_active: bool) -> (u32, u32) {
    let palette = palette(is_dark);
    if is_active { (NAVY, WHITE) } else { (palette.title_off, palette.title_off_ink) }
}

/// The colors of a mode.
fn palette(is_dark: bool) -> &'static Palette {
    if is_dark { &DARK } else { &LIGHT }
}

/// A solid color.
fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

#[cfg(test)]
#[path = "tests/look_tests.rs"]
mod tests;
