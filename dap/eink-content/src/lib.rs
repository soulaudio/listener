//! Drawable e-ink content shared **verbatim** between the firmware
//! (`board-h7a3`'s `display_bringup`) and the host preview (`dap-sim`'s
//! `eink_preview` bin). Because both call the exact same function, a PC preview
//! is always in sync with what the panel draws — there is one source of truth.
//!
//! Content is drawn in `BinaryColor` (`On` = black ink, `Off` = white), the
//! e-paper driver's native colour, and adapts to the target's size via
//! `OriginDimensions`, so the same code renders the dev panel (280×480) and the
//! production panel (800×480).

#![no_std]
#![forbid(unsafe_code)]

use embedded_graphics::mono_font::{ascii::FONT_10X20, MonoTextStyle};
use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{
    Line, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle, Triangle,
};
use embedded_graphics::text::Text;

/// Draw the bring-up / orientation test pattern into `target`'s framebuffer:
/// a 2-px full border, two corner-to-corner diagonals, a solid 20-px square in
/// the top-left, an up-pointing triangle with a `TOP` label, and `SOUL` at
/// centre. One glance resolves coverage, orientation, and mirroring.
///
/// Generic over `D::Error` so it serves both the async driver (`DisplayError`)
/// and a host framebuffer (`Infallible`).
///
/// # Errors
/// Propagates the target's draw error.
pub fn draw_bringup_pattern<D>(target: &mut D) -> Result<(), D::Error>
where
    D: DrawTarget<Color = BinaryColor> + OriginDimensions,
{
    let size = target.size();
    let (w, h) = (size.width as i32, size.height as i32);

    // 2-px full-perimeter border — full-width fill, no edge clip.
    Rectangle::new(Point::new(0, 0), size)
        .into_styled(
            PrimitiveStyleBuilder::new()
                .stroke_color(BinaryColor::On)
                .stroke_width(2)
                .build(),
        )
        .draw(target)?;

    // Two corner-to-corner diagonals — full-area addressing.
    let thin = PrimitiveStyle::with_stroke(BinaryColor::On, 1);
    Line::new(Point::new(0, 0), Point::new(w - 1, h - 1))
        .into_styled(thin)
        .draw(target)?;
    Line::new(Point::new(w - 1, 0), Point::new(0, h - 1))
        .into_styled(thin)
        .draw(target)?;

    // Asymmetric filled marker: top-left only — orientation / mirror check.
    Rectangle::new(Point::new(6, 6), Size::new(20, 20))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(target)?;

    // Up-pointing triangle + `TOP` below it — points at the true top edge.
    Triangle::new(
        Point::new(w / 2, 24),
        Point::new(w / 2 - 22, 60),
        Point::new(w / 2 + 22, 60),
    )
    .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
    .draw(target)?;
    let font = MonoTextStyle::new(&FONT_10X20, BinaryColor::On);
    Text::new("TOP", Point::new(w / 2 - 15, 84), font).draw(target)?;
    Text::new("SOUL", Point::new(w / 2 - 20, h / 2), font).draw(target)?;

    Ok(())
}
