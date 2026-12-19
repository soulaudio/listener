//! [`Icon`] — a small built-in vector glyph (transport controls), drawn with
//! `embedded-graphics` primitives so it scales to any size without a bitmap.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{
    Circle, Line, Primitive, PrimitiveStyleBuilder, Rectangle, RoundedRectangle, Triangle,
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
    selected: bool,
}

impl Icon {
    /// A `size`x`size` icon drawing `glyph` in [`Role::Ink`].
    #[must_use]
    pub const fn new(glyph: Glyph, size: u32) -> Self {
        Icon {
            glyph,
            size,
            role: Role::Ink,
            selected: false,
        }
    }

    /// Set the icon's color role.
    #[must_use]
    pub const fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// Mark this icon **focused/selected**: it's drawn inverted — a filled
    /// rounded chip ([`Role::Ink`]) with the glyph in [`Role::Paper`] — so the
    /// active toolbar action is unmistakable on a 4-level e-ink panel, where a
    /// mere color shift reads too faintly. Unselected icons draw normally.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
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

/// `rect` shrunk by `i` px on every side (clamped to ≥ 1×1). The glyph is drawn in
/// this inset rect so it carries a margin inside its box — the reference's airier
/// proportions — while the selection chip fills the full box around it.
#[allow(clippy::cast_sign_loss, clippy::cast_possible_wrap)]
fn inset_rect(rect: Rectangle, i: i32) -> Rectangle {
    let i = i.max(0);
    let shrink = (i as u32).saturating_mul(2);
    Rectangle::new(
        Point::new(rect.top_left.x + i, rect.top_left.y + i),
        embedded_graphics::geometry::Size::new(
            rect.size.width.saturating_sub(shrink).max(1),
            rect.size.height.saturating_sub(shrink).max(1),
        ),
    )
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
        // A focused icon's glyph stays exactly the same size; a filled rounded chip
        // the size of the whole icon box is drawn behind it as a background (the
        // glyph's own inset margin becomes the chip's padding), and the glyph is
        // inverted (paper on ink). Unfocused draws the glyph in its role color.
        let color = if self.selected {
            let radius = (rect.size.width / 4).max(2);
            RoundedRectangle::with_equal_corners(rect, Size::new(radius, radius).to_eg())
                .into_styled(
                    PrimitiveStyleBuilder::new()
                        .fill_color(theme.color(Role::Ink))
                        .build(),
                )
                .draw(target)?;
            theme.color(Role::Paper)
        } else {
            theme.color(self.role)
        };
        // Draw the glyph inside a margin, so it reads at the reference's airier
        // proportions (not edge-to-edge). Same inset whether or not it's selected.
        let g = inset_rect(rect, (rect.size.width * 7 / 50).max(1) as i32);
        let fill = PrimitiveStyleBuilder::new().fill_color(color).build();
        let stroke = PrimitiveStyleBuilder::new()
            .stroke_color(color)
            .stroke_width((g.size.height / 10).max(1))
            .build();
        let (x0, y0, x1, y1) = corners(g);
        let w = g.size.width;
        let h = g.size.height;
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
                // Four small filled squares in a 2×2 arrangement — the reference has
                // the gap ≈ the square, so the squares read small and well-separated,
                // not as a chunky block.
                let gap = (w / 3).max(1);
                let sq = (w.saturating_sub(gap) / 2).max(1);
                let sq_h = (h.saturating_sub(gap) / 2).max(1);
                let r = (sq / 4).max(1); // the reference squares are gently rounded
                for (dx, dy) in [
                    (0, 0),
                    (sq + gap, 0),
                    (0, sq_h + gap),
                    (sq + gap, sq_h + gap),
                ] {
                    RoundedRectangle::with_equal_corners(
                        Rectangle::new(
                            Point::new(x0 + dx as i32, y0 + dy as i32),
                            Size::new(sq, sq_h).to_eg(),
                        ),
                        Size::new(r, r).to_eg(),
                    )
                    .into_styled(fill)
                    .draw(target)?;
                }
            }
            Glyph::Sort => {
                // Three left-aligned decreasing lines, plus a down arrow on the
                // right (the reference's "sort descending").
                let step = (h / 3).max(1);
                let ll = w * 11 / 20; // lines occupy the left ~55%
                for (i, len) in [ll, ll * 2 / 3, ll / 3].into_iter().enumerate() {
                    let ly = y0 + (i as u32 * step + step / 2) as i32;
                    Line::new(Point::new(x0, ly), Point::new(x0 + len as i32, ly))
                        .into_styled(stroke)
                        .draw(target)?;
                }
                let ax = x1 - (w / 6) as i32;
                Line::new(Point::new(ax, y0), Point::new(ax, y1))
                    .into_styled(stroke)
                    .draw(target)?;
                let a = (w / 4).max(2) as i32;
                Triangle::new(
                    Point::new(ax, y1),
                    Point::new(ax - a / 2, y1 - a),
                    Point::new(ax + a / 2, y1 - a),
                )
                .into_styled(fill)
                .draw(target)?;
            }
            Glyph::Search => {
                // A round lens in the upper-left ~0.62 of the box, with a short handle
                // off its lower-right edge toward the corner (the reference magnifier).
                let d = (w * 5 / 8).max(2);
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
                // Two crossing arrows, flatter than tall — the reference reads as two
                // roughly-horizontal arrows crossing, not a square corner-to-corner X,
                // with the heads on the right.
                let dy = (h as i32) * 28 / 100;
                let yt = ymid - dy;
                let yb = ymid + dy;
                Line::new(Point::new(x0, yb), Point::new(x1, yt))
                    .into_styled(stroke)
                    .draw(target)?;
                Line::new(Point::new(x0, yt), Point::new(x1, yb))
                    .into_styled(stroke)
                    .draw(target)?;
                let a = (w / 5).max(2) as i32;
                Triangle::new(
                    Point::new(x1, yt),
                    Point::new(x1 - a, yt),
                    Point::new(x1, yt + a),
                )
                .into_styled(fill)
                .draw(target)?;
                Triangle::new(
                    Point::new(x1, yb),
                    Point::new(x1 - a, yb),
                    Point::new(x1, yb - a),
                )
                .into_styled(fill)
                .draw(target)?;
            }
            Glyph::Repeat => {
                // A rounded-rectangle loop with directional arrowheads — the
                // top-right points right, the bottom-left points left (the
                // reference's repeat icon).
                let a = (w / 4).max(2) as i32;
                let inset = (a / 2).max(1);
                let iw = w.saturating_sub((inset as u32).saturating_mul(2));
                let ih = h.saturating_sub((inset as u32).saturating_mul(2));
                let left = x0 + inset;
                let top = y0 + inset;
                let right = x1 - inset;
                let bottom = y1 - inset;
                let radius = (ih / 4).max(2);
                RoundedRectangle::with_equal_corners(
                    Rectangle::new(Point::new(left, top), Size::new(iw, ih).to_eg()),
                    Size::new(radius, radius).to_eg(),
                )
                .into_styled(stroke)
                .draw(target)?;
                // Arrowhead on the top edge (points right) — covers the top-right turn.
                Triangle::new(
                    Point::new(right + inset, top),
                    Point::new(right - a / 2, top - a / 2),
                    Point::new(right - a / 2, top + a / 2),
                )
                .into_styled(fill)
                .draw(target)?;
                // Arrowhead on the bottom edge (points left).
                Triangle::new(
                    Point::new(left - inset, bottom),
                    Point::new(left + a / 2, bottom - a / 2),
                    Point::new(left + a / 2, bottom + a / 2),
                )
                .into_styled(fill)
                .draw(target)?;
            }
        }
        Ok(())
    }
}
