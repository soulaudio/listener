//! Layer-2 render -> pixel tests for the `epd-ssd167x` display slice: widget
//! shapes drawn with `embedded_graphics` primitives/text, asserted pixel-for-
//! pixel against ASCII-art patterns via `MockDisplay::assert_pattern`. This
//! locks the *shapes* the e-ink UI draws (a progress-bar block, list rows,
//! a text glyph) independently of the SSD1677/SSD2677 driver and its SPI
//! wire format.
//!
//! Layer-1 framebuffer byte-packing assertions (drawing into a real
//! `Ssd167x` and reading back the packed `WriteRamBW` bytes over a capture
//! SPI) live in the Task 4 golden-SPI test file instead: the driver's
//! framebuffer is private, so packing can only be observed through the SPI
//! transactions it flushes, not through `MockDisplay` (which has no
//! visibility into `epd-ssd167x` at all — it is a generic
//! `embedded-graphics` test double).

use embedded_graphics::{
    mock_display::MockDisplay,
    mono_font::{ascii::FONT_6X10, MonoTextStyleBuilder},
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::{Baseline, Text},
};

/// A filled progress-bar segment renders as a solid block of `On` pixels.
#[test]
fn progress_bar_fills_expected_block() {
    let mut d: MockDisplay<BinaryColor> = MockDisplay::new();
    Rectangle::new(Point::new(0, 0), Size::new(8, 2))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(&mut d)
        .unwrap();
    d.assert_pattern(&[
        "########", //
        "########", //
    ]);
}

/// Two list rows: a filled top row, empty gap, filled bottom row.
#[test]
fn list_rows_render_with_gap() {
    let mut d: MockDisplay<BinaryColor> = MockDisplay::new();
    Rectangle::new(Point::new(0, 0), Size::new(6, 1))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(&mut d)
        .unwrap();
    Rectangle::new(Point::new(0, 2), Size::new(6, 1))
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(&mut d)
        .unwrap();
    d.assert_pattern(&[
        "######", //
        "      ", //
        "######", //
    ]);
}

/// A single glyph drawn with the toolkit's body font (`FONT_6X10`, the same
/// font `eink-ui`'s `Text` widget uses for `TextScale::Body`) renders the
/// expected pixels. `MockDisplay` caps at 64x64, so this exercises exactly
/// one 6x10 character cell.
#[test]
fn text_glyph_renders_expected_pixels() {
    let mut d: MockDisplay<BinaryColor> = MockDisplay::new();
    let style = MonoTextStyleBuilder::new()
        .font(&FONT_6X10)
        .text_color(BinaryColor::On)
        .build();
    Text::with_baseline("1", Point::zero(), style, Baseline::Top)
        .draw(&mut d)
        .unwrap();
    d.assert_pattern(&[
        "     ", //
        "  #  ", //
        " ##  ", //
        "# #  ", //
        "  #  ", //
        "  #  ", //
        "  #  ", //
        "#####", //
    ]);
}
