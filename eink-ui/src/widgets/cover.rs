//! [`Cover`] — a fixed-size album-art slot.
//!
//! With image data it draws a real `Gray4` cover (via [`Image`](super::Image));
//! without, it draws a **placeholder** — a framed square with a crossed-diagonal
//! "no image" hint. The same widget, parameterized by size, serves the home
//! now-playing block (large), the now-playing hero (largest), and browse-row
//! thumbnails (small). On the device the image bytes come from the SD art index;
//! in the sim they come from the host cover pipeline.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::{Line, Primitive, PrimitiveStyle, Rectangle};
use embedded_graphics::Drawable;

use super::Image;
use crate::theme::{Role, Theme};
use crate::widget::{Constraints, DrawError, Size, Widget};

/// A square album-art slot of `size`×`size` pixels. Either a real `Gray4` cover
/// (`image` bytes at `size` width, 4bpp/2px-per-byte) or, when `image` is `None`,
/// a muted framed placeholder with a "no image yet" diagonal.
#[derive(Debug, Clone, Copy)]
pub struct Cover<'a> {
    size: u32,
    role: Role,
    image: Option<&'a [u8]>,
}

impl<'a> Cover<'a> {
    /// A `size`×`size` placeholder (no artwork).
    #[must_use]
    pub const fn new(size: u32) -> Self {
        Cover {
            size,
            role: Role::Muted,
            image: None,
        }
    }

    /// A `size`×`size` cover backed by `data` — a `Gray4` bitmap `size` px wide
    /// (`embedded-graphics` [`ImageRaw`](embedded_graphics::image::ImageRaw)
    /// order: 2 px/byte, high nibble left).
    #[must_use]
    pub const fn image(size: u32, data: &'a [u8]) -> Self {
        Cover {
            size,
            role: Role::Muted,
            image: Some(data),
        }
    }

    /// Set the placeholder frame/diagonal color role (ignored when an image is set).
    #[must_use]
    pub const fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }
}

impl Widget for Cover<'_> {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(Size::new(self.size, self.size))
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        if self.size == 0 {
            return Ok(()); // a zero-size cover (e.g. a text-first list) draws nothing
        }
        if let Some(data) = self.image {
            // Real artwork: the bitmap is `size` wide and centered/clipped by Image.
            return Image::new(data, self.size).draw(target, rect, theme);
        }

        // Placeholder: fit a centered square, frame it, and cross it.
        let d = self.size.min(rect.size.width).min(rect.size.height).max(1);
        let ox =
            rect.top_left.x + i32::try_from(rect.size.width.saturating_sub(d) / 2).unwrap_or(0);
        let oy =
            rect.top_left.y + i32::try_from(rect.size.height.saturating_sub(d) / 2).unwrap_or(0);
        let span = i32::try_from(d.saturating_sub(1)).unwrap_or(0);

        let stroke: PrimitiveStyle<Gray4> = PrimitiveStyle::with_stroke(theme.color(self.role), 1);
        Rectangle::new(Point::new(ox, oy), Size::new(d, d).to_eg())
            .into_styled(stroke)
            .draw(target)?;
        Line::new(Point::new(ox, oy), Point::new(ox + span, oy + span))
            .into_styled(stroke)
            .draw(target)?;
        Line::new(Point::new(ox + span, oy), Point::new(ox, oy + span))
            .into_styled(stroke)
            .draw(target)?;
        Ok(())
    }
}
