//! `Gray4` → 1bpp bridge. Lets the firmware's `Gray4` UI draw through the
//! `BinaryColor` `Ssd167x` driver by thresholding luma. The Phase-E board adapter
//! composes this with the async→sync executor bridge (deferred).

use embedded_graphics::pixelcolor::{BinaryColor, Gray4};
use embedded_graphics::prelude::*;

/// Presents a `Gray4` `DrawTarget` over any `BinaryColor` `DrawTarget` (the driver),
/// thresholding luma (0..=15) at the midpoint: `< 8` → black, else white.
pub struct Gray4Adapter<D> {
    inner: D,
}

impl<D> Gray4Adapter<D> {
    /// Wrap a `BinaryColor` draw target.
    pub const fn new(inner: D) -> Self {
        Self { inner }
    }
    /// Mutable access to the wrapped target (e.g. to call the driver's refresh).
    pub fn inner_mut(&mut self) -> &mut D {
        &mut self.inner
    }
    /// Unwrap.
    pub fn into_inner(self) -> D {
        self.inner
    }
}

/// Midpoint threshold: Gray4 luma `< 8` is "ink" (black), else "paper" (white).
const THRESHOLD: u8 = 8;

impl<D> DrawTarget for Gray4Adapter<D>
where
    D: DrawTarget<Color = BinaryColor> + OriginDimensions,
{
    type Color = Gray4;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.inner.draw_iter(pixels.into_iter().map(|Pixel(p, g)| {
            let bw = if g.luma() < THRESHOLD {
                BinaryColor::On
            } else {
                BinaryColor::Off
            };
            Pixel(p, bw)
        }))
    }
}

impl<D> OriginDimensions for Gray4Adapter<D>
where
    D: DrawTarget<Color = BinaryColor> + OriginDimensions,
{
    fn size(&self) -> Size {
        self.inner.size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A tiny BinaryColor DrawTarget double: records the last color drawn at (0,0).
    struct Probe {
        last: Option<BinaryColor>,
        size: Size,
    }
    impl DrawTarget for Probe {
        type Color = BinaryColor;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            for Pixel(_, c) in pixels {
                self.last = Some(c);
            }
            Ok(())
        }
    }
    impl OriginDimensions for Probe {
        fn size(&self) -> Size {
            self.size
        }
    }

    fn draw_luma(l: u8) -> Option<BinaryColor> {
        let mut a = Gray4Adapter::new(Probe {
            last: None,
            size: Size::new(8, 8),
        });
        a.draw_iter(core::iter::once(Pixel(Point::new(0, 0), Gray4::new(l))))
            .unwrap();
        a.into_inner().last
    }

    #[test]
    fn dark_lumas_map_to_black() {
        assert_eq!(draw_luma(0), Some(BinaryColor::On)); // black
        assert_eq!(draw_luma(7), Some(BinaryColor::On)); // just below midpoint
    }
    #[test]
    fn light_lumas_map_to_white() {
        assert_eq!(draw_luma(8), Some(BinaryColor::Off)); // midpoint → white
        assert_eq!(draw_luma(15), Some(BinaryColor::Off)); // white
    }
    #[test]
    fn size_is_forwarded() {
        let a = Gray4Adapter::new(Probe {
            last: None,
            size: Size::new(280, 480),
        });
        assert_eq!(a.size(), Size::new(280, 480));
    }
}
