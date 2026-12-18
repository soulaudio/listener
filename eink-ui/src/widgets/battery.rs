//! [`Battery`] — a minimal battery charge indicator for a status bar: an outlined
//! body with a terminal nub and a proportional fill. A visual gauge, not a number.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{Primitive, PrimitiveStyleBuilder, Rectangle};
use embedded_graphics::Drawable;

use crate::theme::{Role, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// Intrinsic geometry (pixels): a `BODY_W`×`BODY_H` body plus a `NUB_W`-wide
/// terminal. Sized for a status bar at the panel's Caption scale.
const BODY_W: u32 = 22;
const BODY_H: u32 = 11;
const NUB_W: u32 = 2;
/// Inset of the fill from the body outline — just clears the 1px stroke, so the
/// fill reads as flush (no negative-space gap).
const PAD: u32 = 1;

/// A battery charge indicator. Level is per-mille (`0..=1000`, clamped), drawn as a
/// proportional fill inside an outlined body — crisp at the fixed status-bar size.
///
/// # Examples
///
/// ```
/// use eink_ui::Battery;
/// let full = Battery::new(1000);
/// let low = Battery::new(120);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Battery {
    permille: u16,
    role: Role,
}

impl Battery {
    /// A battery at `permille` charge (`0..=1000`), drawn in [`Role::Ink`].
    #[must_use]
    pub const fn new(permille: u16) -> Self {
        Battery {
            permille,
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

/// `rect`'s top-left `(x0, y0)` as i32. Panel-sized, so the casts cannot wrap.
#[allow(clippy::cast_possible_wrap)]
const fn origin(rect: Rectangle) -> (i32, i32) {
    (rect.top_left.x, rect.top_left.y)
}

impl Widget for Battery {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(Size::new(BODY_W + NUB_W, BODY_H))
    }

    #[allow(clippy::cast_possible_wrap)] // panel-sized dimensions, << i32::MAX
    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        let color = theme.color(self.role);
        let outline = PrimitiveStyleBuilder::new()
            .stroke_color(color)
            .stroke_width(1)
            .build();
        let fill = PrimitiveStyleBuilder::new().fill_color(color).build();

        let (x0, y0) = origin(rect);

        // Body outline (leaves room for the nub on the right).
        Rectangle::new(Point::new(x0, y0), Size::new(BODY_W, BODY_H).to_eg())
            .into_styled(outline)
            .draw(target)?;

        // Terminal nub: half-height, centred, just right of the body.
        let nub_h = (BODY_H / 2).max(1);
        let nub_y = y0 + (BODY_H.saturating_sub(nub_h) / 2) as i32;
        Rectangle::new(
            Point::new(x0 + BODY_W as i32, nub_y),
            Size::new(NUB_W, nub_h).to_eg(),
        )
        .into_styled(fill)
        .draw(target)?;

        // Proportional fill inside the body (inset by PAD on every side).
        let inner_w = BODY_W.saturating_sub(2 * PAD);
        let inner_h = BODY_H.saturating_sub(2 * PAD);
        let level = self.permille.min(1000);
        let fill_w = inner_w * u32::from(level) / 1000;
        if fill_w > 0 && inner_h > 0 {
            Rectangle::new(
                Point::new(x0 + PAD as i32, y0 + PAD as i32),
                Size::new(fill_w, inner_h).to_eg(),
            )
            .into_styled(fill)
            .draw(target)?;
        }
        Ok(())
    }
}
