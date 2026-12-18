//! [`Icon`] — a small built-in vector glyph (transport controls), drawn with
//! `embedded-graphics` primitives so it scales to any size without a bitmap.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{
    Circle, Line, Primitive, PrimitiveStyleBuilder, Rectangle, Triangle,
};
use embedded_graphics::Drawable;

use crate::theme::{Role, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// The built-in glyph set. v1 covers the transport controls a music player's
/// Now-Playing screen needs; more can be added without changing the [`Icon`] API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Glyph {
    /// A right-pointing filled triangle (▶).
    Play,
    /// Two vertical bars (⏸).
    Pause,
    /// A filled square (⏹).
    Stop,
    /// Right-pointing triangle against a trailing bar (⏭).
    Next,
    /// A leading bar against a left-pointing triangle (⏮).
    Prev,
    /// A 2×2 grid of squares — the "grid / tile view" action.
    Grid,
    /// Descending horizontal lines — the "sort / filter" action.
    Sort,
    /// A magnifier — the "search" action.
    Search,
    /// Two crossing arrows — the "shuffle" action.
    Shuffle,
    /// Two opposed horizontal arrows — the "repeat / loop" action.
    Repeat,
}

/// A fixed-size square icon rendering one of the built-in [`Glyph`]s in a
/// [`Role`] color (default [`Role::Ink`]). Drawn from primitives, so it is crisp
/// at any `size`.
///
/// # Examples
///
/// ```
/// use eink_ui::{Icon, Role};
/// use eink_ui::widgets::Glyph;
///
/// let play = Icon::new(Glyph::Play, 40);
/// let paused = Icon::new(Glyph::Pause, 40).role(Role::Muted);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Icon {
    glyph: Glyph,
    size: u32,
    role: Role,
}

impl Icon {
    /// A `size`x`size` icon drawing `glyph` in [`Role::Ink`].
    #[must_use]
    pub const fn new(glyph: Glyph, size: u32) -> Self {
        Icon {
            glyph,
            size,
            role: Role::Ink,
        }
    }

    /// Set the icon's color role.
    #[must_use]
    pub const fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
}

/// `rect`'s top-left and bottom-right as `(x0, y0, x1, y1)` i32 coordinates.
#[allow(clippy::cast_possible_wrap)] // display-sized rects, << i32::MAX
fn corners(rect: Rectangle) -> (i32, i32, i32, i32) {
    let x0 = rect.top_left.x;
    let y0 = rect.top_left.y;
    let x1 = x0.saturating_add(rect.size.width.saturating_sub(1) as i32);
    let y1 = y0.saturating_add(rect.size.height.saturating_sub(1) as i32);
    (x0, y0, x1, y1)
}

impl Widget for Icon {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(Size::new(self.size, self.size))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        let fill = PrimitiveStyleBuilder::new()
            .fill_color(theme.color(self.role))
            .build();
        let stroke = PrimitiveStyleBuilder::new()
            .stroke_color(theme.color(self.role))
            .stroke_width((rect.size.height / 12).max(1))
            .build();
        let (x0, y0, x1, y1) = corners(rect);
        let w = rect.size.width;
        let h = rect.size.height;
        // A bar one-third of the width, and the gap between paired bars.
        let bar_w = (w / 3).max(1);
        let ymid = y0.saturating_add(h.saturating_sub(1) as i32 / 2);

        match self.glyph {
            Glyph::Play => {
                Triangle::new(Point::new(x0, y0), Point::new(x0, y1), Point::new(x1, ymid))
                    .into_styled(fill)
                    .draw(target)?;
            }
            Glyph::Stop => {
                rect.into_styled(fill).draw(target)?;
            }
            Glyph::Pause => {
                let bar = |x: i32| Rectangle::new(Point::new(x, y0), Size::new(bar_w, h).to_eg());
                bar(x0).into_styled(fill).draw(target)?;
                bar(x1.saturating_sub(bar_w as i32).saturating_add(1))
                    .into_styled(fill)
                    .draw(target)?;
            }
            Glyph::Next => {
                // Triangle in the left two-thirds, bar at the right edge.
                let tri_x1 = x1.saturating_sub(bar_w as i32);
                Triangle::new(
                    Point::new(x0, y0),
                    Point::new(x0, y1),
                    Point::new(tri_x1, ymid),
                )
                .into_styled(fill)
                .draw(target)?;
                Rectangle::new(
                    Point::new(x1.saturating_sub(bar_w as i32).saturating_add(1), y0),
                    Size::new(bar_w, h).to_eg(),
                )
                .into_styled(fill)
                .draw(target)?;
            }
            Glyph::Prev => {
                // Bar at the left edge, left-pointing triangle in the right two-thirds.
                Rectangle::new(Point::new(x0, y0), Size::new(bar_w, h).to_eg())
                    .into_styled(fill)
                    .draw(target)?;
                let tri_x0 = x0.saturating_add(bar_w as i32);
                Triangle::new(
                    Point::new(x1, y0),
                    Point::new(x1, y1),
                    Point::new(tri_x0, ymid),
                )
                .into_styled(fill)
                .draw(target)?;
            }
            Glyph::Grid => {
                // Four filled squares in a 2×2 arrangement with a small gap.
                let gap = (w / 8).max(1);
                let sq = (w.saturating_sub(gap) / 2).max(1);
                let sq_h = (h.saturating_sub(gap) / 2).max(1);
                for (dx, dy) in [
                    (0, 0),
                    (sq + gap, 0),
                    (0, sq_h + gap),
                    (sq + gap, sq_h + gap),
                ] {
                    Rectangle::new(
                        Point::new(x0 + dx as i32, y0 + dy as i32),
                        Size::new(sq, sq_h).to_eg(),
                    )
                    .into_styled(fill)
                    .draw(target)?;
                }
            }
            Glyph::Sort => {
                // Three left-aligned lines of descending length.
                let step = (h / 3).max(1);
                for (i, len) in [w, w * 2 / 3, w / 3].into_iter().enumerate() {
                    let ly = y0 + (i as u32 * step + step / 2) as i32;
                    Line::new(Point::new(x0, ly), Point::new(x0 + len as i32, ly))
                        .into_styled(stroke)
                        .draw(target)?;
                }
            }
            Glyph::Search => {
                // A ring filling most of the box, plus a short handle off its
                // lower-right edge to the corner (a magnifier).
                let d = (w * 3 / 4).max(2);
                Circle::new(Point::new(x0, y0), d)
                    .into_styled(stroke)
                    .draw(target)?;
                // Start on the ring's SE edge (~0.85·d from the top-left origin).
                let e = (d as i32).saturating_mul(85) / 100;
                Line::new(Point::new(x0 + e, y0 + e), Point::new(x1, y1))
                    .into_styled(stroke)
                    .draw(target)?;
            }
            Glyph::Shuffle => {
                // Two crossing diagonals with arrowheads on the right.
                Line::new(Point::new(x0, y0), Point::new(x1, y1))
                    .into_styled(stroke)
                    .draw(target)?;
                Line::new(Point::new(x0, y1), Point::new(x1, y0))
                    .into_styled(stroke)
                    .draw(target)?;
                let a = (w / 4).max(2) as i32;
                Triangle::new(
                    Point::new(x1, y1),
                    Point::new(x1 - a, y1),
                    Point::new(x1, y1 - a),
                )
                .into_styled(fill)
                .draw(target)?;
                Triangle::new(
                    Point::new(x1, y0),
                    Point::new(x1 - a, y0),
                    Point::new(x1, y0 + a),
                )
                .into_styled(fill)
                .draw(target)?;
            }
            Glyph::Repeat => {
                // Two stacked horizontal bars with opposed arrowheads (a cycle):
                // top bar points right, bottom bar points left.
                let a = (w / 4).max(2) as i32;
                let ty = y0.saturating_add((h / 4) as i32);
                let by = y1.saturating_sub((h / 4) as i32);
                Line::new(Point::new(x0, ty), Point::new(x1, ty))
                    .into_styled(stroke)
                    .draw(target)?;
                Triangle::new(
                    Point::new(x1, ty),
                    Point::new(x1 - a, ty - a / 2),
                    Point::new(x1 - a, ty + a / 2),
                )
                .into_styled(fill)
                .draw(target)?;
                Line::new(Point::new(x0, by), Point::new(x1, by))
                    .into_styled(stroke)
                    .draw(target)?;
                Triangle::new(
                    Point::new(x0, by),
                    Point::new(x0 + a, by - a / 2),
                    Point::new(x0 + a, by + a / 2),
                )
                .into_styled(fill)
                .draw(target)?;
            }
        }
        Ok(())
    }
}
