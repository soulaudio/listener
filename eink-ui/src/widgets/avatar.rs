//! [`Avatar`] — a circular image slot, the round cousin of [`Cover`](super::Cover).
//!
//! Artists render as a ring placeholder (a framed circle, standing in for the
//! photo until the art pipeline lands); genres render as a filled disc (standing
//! in for the reference's icon-in-circle). Both are centered in the given rect,
//! so the caller can hand the widget a wider cell and let it self-center.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{Circle, Primitive, PrimitiveStyle, Rectangle};
use embedded_graphics::Drawable;

use crate::theme::{Role, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// A circular avatar `size`×`size` pixels. `filled` → a solid disc (genre
/// placeholder); otherwise a 1px ring (artist placeholder). Drawn in
/// [`Role::Muted`] by default (stays dark on the 1-bit panel).
#[derive(Debug, Clone, Copy)]
pub struct Avatar {
    size: u32,
    filled: bool,
    role: Role,
}

impl Avatar {
    /// A ring placeholder `size`×`size` pixels.
    #[must_use]
    pub const fn new(size: u32) -> Self {
        Avatar {
            size,
            filled: false,
            role: Role::Muted,
        }
    }

    /// Solid disc (`true`) vs ring (`false`).
    #[must_use]
    pub const fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }

    /// Set the color role.
    #[must_use]
    pub const fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
}

impl Widget for Avatar {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(Size::new(self.size, self.size))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        let d = self.size.min(rect.size.width).min(rect.size.height).max(1);
        let ox =
            rect.top_left.x + i32::try_from(rect.size.width.saturating_sub(d) / 2).unwrap_or(0);
        let oy =
            rect.top_left.y + i32::try_from(rect.size.height.saturating_sub(d) / 2).unwrap_or(0);
        let color = theme.color(self.role);
        let style: PrimitiveStyle<Gray4> = if self.filled {
            PrimitiveStyle::with_fill(color)
        } else {
            PrimitiveStyle::with_stroke(color, 1)
        };
        Circle::new(Point::new(ox, oy), d)
            .into_styled(style)
            .draw(target)?;
        Ok(())
    }
}
