//! The boot/loading screen: the Soul Audio mark, centered on white, nothing else.
//!
//! Shown at cold boot while the device initializes (the board calls [`render`] as
//! soon as the panel is up). It is deliberately bare — just the mark — so the
//! first thing a user sees is unmistakably Soul Audio, with nothing that could
//! read as a stall or an error. A degraded/failed boot is a *separate* screen
//! (the healthcheck error view); this one simply means "coming up".
//!
//! Like the other [`crate::screens`], it renders against a generic
//! `DrawTarget<Color = Gray4>`, so it is host-golden-testable and identical on
//! the panel and in `dap-sim`.

use embedded_graphics::prelude::*;

use eink_ui::{Image, Theme, Widget};

use super::soul_mark::{SOUL_MARK_GRAY4, SOUL_MARK_HEIGHT, SOUL_MARK_WIDTH};
use crate::display::{DisplayError, Gray4};

/// Compile-time guard: the baked buffer is exactly the mark's declared size
/// (`Gray4` packs 2 px/byte, so a row is `width.div_ceil(2)` bytes). A corrupt or
/// mis-sized regeneration fails the build here instead of drawing garbage — and
/// it ties [`SOUL_MARK_HEIGHT`] into non-test code so the asset stays whole.
#[allow(clippy::cast_possible_truncation)] // panel-sized dimensions, << usize::MAX
const _: () = assert!(
    SOUL_MARK_GRAY4.len() == SOUL_MARK_WIDTH.div_ceil(2) as usize * SOUL_MARK_HEIGHT as usize,
    "baked Soul mark buffer size does not match its declared dimensions",
);

/// Draw the loading screen onto `d`: the Soul mark centered on a white field.
///
/// The [`Image`] widget centers itself within the rect it is given, so it
/// receives the whole panel.
///
/// # Errors
/// [`DisplayError::Bus`] if a draw call into `d` fails (see
/// [`crate::screens::now_playing::render`] for why `D::Error` maps to `Bus`).
pub fn render<D: DrawTarget<Color = Gray4>>(d: &mut D) -> Result<(), DisplayError> {
    d.clear(Gray4::WHITE).map_err(|_| DisplayError::Bus)?;

    let mark = Image::new(SOUL_MARK_GRAY4, SOUL_MARK_WIDTH);
    let area = d.bounding_box();
    let theme = Theme::default();
    mark.draw(d, area, &theme).map_err(|_| DisplayError::Bus)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TinyDisplay {
        width: u32,
        height: u32,
        pixels: std::vec::Vec<Gray4>,
    }
    impl TinyDisplay {
        fn new(width: u32, height: u32) -> Self {
            Self {
                width,
                height,
                pixels: std::vec![Gray4::WHITE; (width * height) as usize],
            }
        }
    }
    impl DrawTarget for TinyDisplay {
        type Color = Gray4;
        type Error = core::convert::Infallible;
        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = embedded_graphics::Pixel<Self::Color>>,
        {
            for embedded_graphics::Pixel(p, c) in pixels {
                if p.x >= 0 && p.y >= 0 && (p.x as u32) < self.width && (p.y as u32) < self.height {
                    self.pixels[(p.y as u32 * self.width + p.x as u32) as usize] = c;
                }
            }
            Ok(())
        }
    }
    impl embedded_graphics::geometry::OriginDimensions for TinyDisplay {
        fn size(&self) -> embedded_graphics::geometry::Size {
            embedded_graphics::geometry::Size::new(self.width, self.height)
        }
    }

    const PANEL_W: u32 = 280;
    const PANEL_H: u32 = 480;

    #[test]
    fn draws_the_mark_and_nothing_else() {
        let mut d = TinyDisplay::new(PANEL_W, PANEL_H);
        render(&mut d).expect("render on a healthy display");

        // The mark is centered, so every inked pixel must fall inside the mark's
        // centered bounding box — nothing bleeds into the margins.
        let x0 = (PANEL_W - SOUL_MARK_WIDTH) / 2;
        let y0 = (PANEL_H - SOUL_MARK_HEIGHT) / 2;
        let (x1, y1) = (x0 + SOUL_MARK_WIDTH, y0 + SOUL_MARK_HEIGHT);

        let mut inked = 0usize;
        for y in 0..PANEL_H {
            for x in 0..PANEL_W {
                if d.pixels[(y * PANEL_W + x) as usize] != Gray4::WHITE {
                    inked += 1;
                    assert!(
                        (x0..x1).contains(&x) && (y0..y1).contains(&y),
                        "inked pixel ({x},{y}) outside the centered mark box \
                         [{x0},{x1})x[{y0},{y1})"
                    );
                }
            }
        }
        assert!(
            inked > 100,
            "the mark must actually draw (got {inked} inked px)"
        );
    }
}
