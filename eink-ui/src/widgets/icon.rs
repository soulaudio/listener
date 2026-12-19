//! [`Icon`] — a small built-in vector glyph (transport controls), drawn with
//! `embedded-graphics` primitives so it scales to any size without a bitmap.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{
    Circle, Line, Polyline, Primitive, PrimitiveStyleBuilder, Rectangle, RoundedRectangle, Triangle,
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

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap
    )]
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

        // The header action glyphs (Grid/Sort/Search/Shuffle) are transcribed 1:1
        // from Lucide's 24×24 outline geometry: `p` maps a Lucide coordinate into a
        // lightly-inset action rect, and `astroke` is Lucide's 2/24 stroke weight.
        // This matches the reference icon set exactly rather than approximating it.
        let ga = inset_rect(rect, (rect.size.width * 2 / 25).max(1) as i32);
        let ax0 = ga.top_left.x;
        let ay0 = ga.top_left.y;
        let agw = ga.size.width as f32;
        let agh = ga.size.height as f32;
        let p = |lx: f32, ly: f32| {
            Point::new(
                ax0 + (lx * agw / 24.0 + 0.5) as i32,
                ay0 + (ly * agh / 24.0 + 0.5) as i32,
            )
        };
        let astroke = PrimitiveStyleBuilder::new()
            .stroke_color(color)
            .stroke_width((ga.size.width * 2 / 24).max(1))
            .build();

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
                // Lucide `layout-grid`: four rounded 7×7 squares at (3,3)/(14,3)/
                // (14,14)/(3,14), OUTLINED at the same 2/24 stroke as the other action
                // icons. A *filled* grid reads far darker/heavier than the thin-stroked
                // sort/search/shuffle — especially on e-ink, where a solid fill renders
                // solid-dark while a 1px stroke renders light — so it's outlined to keep
                // all four at a consistent weight.
                let s = (7.0 * agw / 24.0 + 0.5) as u32;
                let rad = (ga.size.width / 24).max(1);
                for (lx, ly) in [(3.0, 3.0), (14.0, 3.0), (14.0, 14.0), (3.0, 14.0)] {
                    RoundedRectangle::with_equal_corners(
                        Rectangle::new(p(lx, ly), Size::new(s, s).to_eg()),
                        Size::new(rad, rad).to_eg(),
                    )
                    .into_styled(astroke)
                    .draw(target)?;
                }
            }
            Glyph::Sort => {
                // Reference "sort descending": three left-aligned descending lines
                // (Lucide's 10/7/4 lengths at y=4/8/12) with a down arrow on the right.
                Line::new(p(2.0, 4.0), p(12.0, 4.0))
                    .into_styled(astroke)
                    .draw(target)?;
                Line::new(p(2.0, 8.0), p(9.0, 8.0))
                    .into_styled(astroke)
                    .draw(target)?;
                Line::new(p(2.0, 12.0), p(6.0, 12.0))
                    .into_styled(astroke)
                    .draw(target)?;
                Line::new(p(18.0, 4.0), p(18.0, 20.0))
                    .into_styled(astroke)
                    .draw(target)?;
                Polyline::new(&[p(14.0, 16.0), p(18.0, 20.0), p(22.0, 16.0)])
                    .into_styled(astroke)
                    .draw(target)?;
            }
            Glyph::Search => {
                // Lucide `search`: a ring (centre 11,11 r8) and a handle from its SE
                // edge (16.66,16.66) to (21,21).
                let dia = (16.0 * agw / 24.0 + 0.5) as u32;
                Circle::new(p(3.0, 3.0), dia)
                    .into_styled(astroke)
                    .draw(target)?;
                Line::new(p(16.66, 16.66), p(21.0, 21.0))
                    .into_styled(astroke)
                    .draw(target)?;
            }
            Glyph::Shuffle => {
                // Lucide `shuffle`: two right-pointing arrows that cross; the second is
                // broken in the middle where it passes under the first. Path arcs are
                // approximated by their endpoints.
                Polyline::new(&[
                    p(2.0, 18.0),
                    p(7.27, 16.3),
                    p(12.73, 7.7),
                    p(16.03, 6.0),
                    p(22.0, 6.0),
                ])
                .into_styled(astroke)
                .draw(target)?;
                Polyline::new(&[p(18.0, 2.0), p(22.0, 6.0), p(18.0, 10.0)])
                    .into_styled(astroke)
                    .draw(target)?;
                Polyline::new(&[p(2.0, 6.0), p(7.57, 8.2)])
                    .into_styled(astroke)
                    .draw(target)?;
                Polyline::new(&[
                    p(12.3, 15.75),
                    p(12.66, 16.2),
                    p(15.96, 18.0),
                    p(22.0, 18.0),
                ])
                .into_styled(astroke)
                .draw(target)?;
                Polyline::new(&[p(18.0, 14.0), p(22.0, 18.0), p(18.0, 22.0)])
                    .into_styled(astroke)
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
