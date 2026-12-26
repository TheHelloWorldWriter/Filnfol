//! The dotted lines and the plus and minus boxes in front of the tree's rows.

use gpui_kit::{
    Bounds, Hsla, IntoElement, Pixels, Styled as _, Window, canvas, checkerboard, fill, point, px,
    size,
};

use crate::look::Look;

/// Height of a row.
pub const ROW_HEIGHT: Pixels = px(24.);

/// Width of one level.
pub const LEVEL_WIDTH: Pixels = px(20.);

/// Space before the first level.
const MARGIN: Pixels = px(2.);

/// From the left edge of a level to its vertical line.
const LINE_OFFSET: Pixels = px(8.);

/// Width and height of a box.
const BOX_SIZE: Pixels = px(9.);

/// Width of the first `levels` levels.
pub fn width(levels: usize) -> Pixels {
    MARGIN + LEVEL_WIDTH * levels as f32
}

/// What is drawn in front of one row.
pub struct Lines {
    /// For each level down to the row, whether another row of that level follows below.
    pub levels: Vec<bool>,
    /// Whether this is the first row of the tree.
    pub is_first: bool,
    /// For a folder, whether it is open.
    pub is_open: Option<bool>,
    /// Color of the lines.
    pub color: Hsla,
    /// Whether the row is selected.
    pub is_selected: bool,
}

impl Lines {
    /// An element that fills the row and draws the lines.
    pub fn render(self, look: Look) -> impl IntoElement {
        canvas(|_, _, _| {}, move |bounds, (), window, _| self.paint(bounds, look, window))
            .absolute()
            .inset_0()
    }

    /// Draws everything on whole screen pixels.
    fn paint(&self, row: Bounds<Pixels>, look: Look, window: &mut Window) {
        let line = look.line();
        let dots = checkerboard(self.color, look.line_pixels());
        let top = window.pixel_snap(row.top());
        let bottom = window.pixel_snap(row.bottom());
        let middle = window.pixel_snap(row.center().y);
        let Some(last) = self.levels.len().checked_sub(1) else {
            return;
        };
        let line_of = |level: usize| row.left() + width(level) + LINE_OFFSET;

        for (level, is_followed) in self.levels.iter().copied().enumerate() {
            let is_own = level == last;
            if !is_own && !is_followed {
                continue;
            }
            let start = if is_own && self.is_first { middle } else { top };
            let end = if is_followed { bottom } else { middle + line };
            let left = window.pixel_snap(line_of(level));
            let bounds = Bounds::new(point(left, start), size(line, end - start));
            window.paint_quad(fill(bounds, dots));
        }
        let left = window.pixel_snap(line_of(last));
        let right = window.pixel_snap(row.left() + width(last + 1));
        let bounds = Bounds::new(point(left, middle), size(right - left, line));
        window.paint_quad(fill(bounds, dots));

        if let Some(is_open) = self.is_open {
            self.paint_box(
                Bounds::new(point(left, middle), size(line, line)),
                is_open,
                look,
                window,
            );
        }
    }

    /// Draws a box with a plus or minus around `center`, which is one dot in size.
    fn paint_box(&self, center: Bounds<Pixels>, is_open: bool, look: Look, window: &mut Window) {
        // The same whole number of pixels on each side of the center.
        let half = window.pixel_snap((BOX_SIZE - look.line()) / 2.);
        let border = if self.is_selected { look.well } else { look.dots };
        window.paint_quad(fill(center.dilate(half), border));
        window.paint_quad(fill(center.dilate(half - look.line()), look.well));
        let arm = window.pixel_snap(half / 2.);
        let mut minus = center;
        minus.origin.x -= arm;
        minus.size.width += arm * 2.;
        window.paint_quad(fill(minus, look.ink));
        if !is_open {
            let mut stroke = center;
            stroke.origin.y -= arm;
            stroke.size.height += arm * 2.;
            window.paint_quad(fill(stroke, look.ink));
        }
    }
}
