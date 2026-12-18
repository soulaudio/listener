//! [`Toggle`] — a pill on/off switch for settings rows.
//!
//! On: a filled pill with the knob to the right. Off: an outlined pill with the
//! knob to the left. Both read on the 1-bit panel (the filled pill is ink, the
//! on-knob is paper punched out of it; the off pill and knob are muted).

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{
    Circle, Primitive, PrimitiveStyle, Rectangle, RoundedRectangle,
};
use embedded_graphics::Drawable;

use crate::theme::{Role, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// Pill width, height, knob diameter, and knob inset (pixels).
const PILL_W: u32 = 26;
const PILL_H: u32 = 14;
const KNOB: u32 = 10;
const INSET: u32 = 2;

/// A settings on/off switch. `on` selects the filled/right vs outlined/left look.
#[derive(Debug, Clone, Copy)]
pub struct Toggle {
    on: bool,
}

impl Toggle {
    /// A switch in the `on` (`true`) or `off` (`false`) state.
    #[must_use]
    pub const fn new(on: bool) -> Self {
        Toggle { on }
    }
}

impl Widget for Toggle {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(Size::new(PILL_W, PILL_H))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        let pw = PILL_W.min(rect.size.width);
        let ph = PILL_H.min(rect.size.height);
        let ox =
            rect.top_left.x + i32::try_from(rect.size.width.saturating_sub(pw) / 2).unwrap_or(0);
        let oy =
            rect.top_left.y + i32::try_from(rect.size.height.saturating_sub(ph) / 2).unwrap_or(0);

        let pill = Rectangle::new(Point::new(ox, oy), Size::new(pw, ph).to_eg());
        let radii = Size::new(ph / 2, ph / 2).to_eg();
        let knob = KNOB.min(ph.saturating_sub(INSET * 2)).max(1);
        let knob_y = oy + i32::try_from(ph.saturating_sub(knob) / 2).unwrap_or(0);

        if self.on {
            let fill: PrimitiveStyle<Gray4> = PrimitiveStyle::with_fill(theme.color(Role::Ink));
            RoundedRectangle::with_equal_corners(pill, radii)
                .into_styled(fill)
                .draw(target)?;
            let knob_x = ox + i32::try_from(pw.saturating_sub(INSET + knob)).unwrap_or(0);
            Circle::new(Point::new(knob_x, knob_y), knob)
                .into_styled(PrimitiveStyle::with_fill(theme.color(Role::Paper)))
                .draw(target)?;
        } else {
            let stroke: PrimitiveStyle<Gray4> =
                PrimitiveStyle::with_stroke(theme.color(Role::Muted), 1);
            RoundedRectangle::with_equal_corners(pill, radii)
                .into_styled(stroke)
                .draw(target)?;
            let knob_x = ox + i32::try_from(INSET).unwrap_or(0);
            Circle::new(Point::new(knob_x, knob_y), knob)
                .into_styled(PrimitiveStyle::with_fill(theme.color(Role::Muted)))
                .draw(target)?;
        }
        Ok(())
    }
}
