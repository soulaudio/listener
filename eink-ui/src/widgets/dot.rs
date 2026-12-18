//! [`Dot`] — a small selection bullet: a filled disc when selected, a ring when
//! not. The reference marks the current list row with exactly this trailing
//! indicator (filled ● vs hollow ○), and both stay dark so they survive the
//! panel's 1-bit threshold (a lightened "faint" dot would vanish to white).

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{Circle, Primitive, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::Drawable;

use crate::theme::{Role, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// Bullet diameter, pixels.
const DIAMETER: u32 = 7;

/// A list selection bullet. `filled` → a solid disc (the selected row); otherwise
/// a 1px ring. Drawn in [`Role::Ink`] by default.
#[derive(Debug, Clone, Copy)]
pub struct Dot {
    filled: bool,
    role: Role,
}

impl Dot {
    /// A bullet: `filled` for the selected row, a ring otherwise.
    #[must_use]
    pub const fn new(filled: bool) -> Self {
        Dot {
            filled,
            role: Role::Ink,
        }
    }

    /// Set the color role.
    #[must_use]
    pub const fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
}

impl Widget for Dot {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(Size::new(DIAMETER, DIAMETER))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        let color = theme.color(self.role);
        let style = if self.filled {
            PrimitiveStyleBuilder::new().fill_color(color).build()
        } else {
            PrimitiveStyleBuilder::new()
                .stroke_color(color)
                .stroke_width(1)
                .build()
        };
        // Centre the disc in the rect (it may be taller than DIAMETER in a row).
        let d = DIAMETER.min(rect.size.width).min(rect.size.height).max(1);
        let cx =
            rect.top_left.x + i32::try_from(rect.size.width.saturating_sub(d) / 2).unwrap_or(0);
        let cy =
            rect.top_left.y + i32::try_from(rect.size.height.saturating_sub(d) / 2).unwrap_or(0);
        Circle::new(Point::new(cx, cy), d)
            .into_styled(style)
            .draw(target)?;
        Ok(())
    }
}
