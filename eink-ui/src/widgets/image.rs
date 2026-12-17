//! [`Image`] — the toolkit's one raster widget: a borrowed `Gray4` bitmap drawn
//! centered in its rect.
//!
//! Every other widget here is vector/primitive (it scales without a bitmap), but
//! baked artwork — the boot logo above all — is genuinely raster, so it needs a
//! pixel path. This stays inside the toolkit's dependency budget: the backing
//! [`ImageRaw`] is part of `embedded-graphics`, not a new dependency, and the
//! pixel data is borrowed (`&'a [u8]`, typically a `const` in flash) — no alloc.

use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Point};
use embedded_graphics::image::{Image as EgImage, ImageRaw};
use embedded_graphics::pixelcolor::Gray4;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::Drawable;

use crate::theme::Theme;
use crate::widget::{Constraints, DrawError, Size, Widget};

/// A raster image: a borrowed `Gray4` bitmap drawn **centered** within its draw
/// rect. Its intrinsic size is the bitmap's own dimensions, so in a flex layout
/// it occupies exactly the artwork's width and height.
///
/// `Gray4` is the panel's native depth (the same the other screens render in),
/// so a 4-level asset keeps feathered edges — no 1-bit stippling. The pixel data
/// is held by reference; nothing is copied or allocated.
///
/// Unlike the vector widgets, [`Image`] is **not** recolored by the [`Theme`] —
/// the bitmap carries its own tones.
///
/// # Examples
///
/// ```
/// use eink_ui::Image;
///
/// // A 2x2 all-black tile (Gray4 is 2 px/byte; `0x00` is two black pixels).
/// let tile = Image::new(&[0x00, 0x00], 2);
/// assert_eq!((tile.size().w, tile.size().h), (2, 2));
/// ```
#[derive(Debug, Clone)]
pub struct Image<'a> {
    raw: ImageRaw<'a, Gray4>,
}

impl<'a> Image<'a> {
    /// A `width`-wide `Gray4` image from `data` (4 bpp, 2 px/byte in
    /// `embedded-graphics` [`ImageRaw`] order; the high nibble is the left pixel).
    ///
    /// The height is derived from the buffer length: `data.len()` must be
    /// `width.div_ceil(2) * height` bytes. A buffer that is not a whole number of
    /// rows is truncated to the rows that fit (an `embedded-graphics` behavior).
    #[must_use]
    pub fn new(data: &'a [u8], width: u32) -> Self {
        Image {
            raw: ImageRaw::new(data, width),
        }
    }

    /// The image's intrinsic pixel size (what [`Widget::measure`] reports before
    /// clamping).
    #[must_use]
    pub fn size(&self) -> Size {
        Size::from_eg(self.raw.size())
    }
}

impl Widget for Image<'_> {
    fn measure(&self, limits: Constraints, _theme: &Theme) -> Size {
        limits.clamp(self.size())
    }

    fn draw<D: DrawTarget<Color = Gray4>>(
        &self,
        target: &mut D,
        rect: Rectangle,
        _theme: &Theme,
    ) -> Result<(), DrawError<D::Error>> {
        // Center the bitmap in `rect`. If the artwork is larger than the rect the
        // offset goes negative and `embedded-graphics` clips it — never panics,
        // per the `Widget::draw` contract.
        let img = self.raw.size();
        let origin = Point::new(
            rect.top_left.x + center_offset(rect.size.width, img.width),
            rect.top_left.y + center_offset(rect.size.height, img.height),
        );
        EgImage::new(&self.raw, origin).draw(target)?;
        Ok(())
    }
}

/// The left/top offset that centers an `inner`-sized span inside an `outer`-sized
/// one. Negative when the inner span is larger (the image overhangs and is
/// clipped). Panel-sized values, so the `i32` casts cannot wrap.
#[allow(clippy::cast_possible_wrap)]
const fn center_offset(outer: u32, inner: u32) -> i32 {
    (outer as i32 - inner as i32) / 2
}
