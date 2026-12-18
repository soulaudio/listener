//! [`Cover`] — a fixed-size album-art slot.
//!
//! Until the art pipeline lands (decoded cover thumbnails from the SD index),
//! this renders a **placeholder**: a framed square with a crossed-diagonal
//! "no image" hint, drawn in a muted role. The same widget, parameterized by
//! size, serves the home now-playing block (large) and browse-row thumbnails
//! (small). A later revision carries an [`Image`](super::Image) of the real
//! cover in the same box.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{Line, Primitive, PrimitiveStyle, Rectangle};
use embedded_graphics::Drawable;

use crate::theme::{Role, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// A square album-art placeholder of `size`×`size` pixels. Drawn as a 1px frame
/// with two faint diagonals, in [`Role::Muted`] by default (stays dark on the
/// 1-bit panel).
#[derive(Debug, Clone, Copy)]
pub struct Cover {
    size: u32,
    role: Role,
}

impl Cover {
    /// A `size`×`size` placeholder.
    #[must_use]
    pub const fn new(size: u32) -> Self {
        Cover {
            size,
            role: Role::Muted,
        }
    }

    /// Set the frame/diagonal color role.
    #[must_use]
    pub const fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
}

impl Widget for Cover {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(Size::new(self.size, self.size))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        // Fit a centered square inside the given rect (the row may be taller).
        let d = self.size.min(rect.size.width).min(rect.size.height).max(1);
        let ox =
            rect.top_left.x + i32::try_from(rect.size.width.saturating_sub(d) / 2).unwrap_or(0);
        let oy =
            rect.top_left.y + i32::try_from(rect.size.height.saturating_sub(d) / 2).unwrap_or(0);
        let span = i32::try_from(d.saturating_sub(1)).unwrap_or(0);

        let stroke: PrimitiveStyle<Gray4> = PrimitiveStyle::with_stroke(theme.color(self.role), 1);

        // Frame.
        Rectangle::new(Point::new(ox, oy), Size::new(d, d).to_eg())
            .into_styled(stroke)
            .draw(target)?;
        // Crossed diagonals — the "no image yet" hint.
        Line::new(Point::new(ox, oy), Point::new(ox + span, oy + span))
            .into_styled(stroke)
            .draw(target)?;
        Line::new(Point::new(ox + span, oy), Point::new(ox, oy + span))
            .into_styled(stroke)
            .draw(target)?;
        Ok(())
    }
}
