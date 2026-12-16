//! `eink_preview` — renders the **shared** `eink_content` bring-up pattern to a PNG
//! at the dev panel's resolution (Waveshare37, 280×480), so the e-ink content can be
//! eyeballed on a PC exactly as `board-h7a3` draws it on the panel (one source of
//! truth). Invoked via `cargo xtask preview [out.png]`.
//!
//! Host tooling: `expect`/`?` on I/O is fine here (not embedded code).
#![allow(clippy::expect_used)]

use std::convert::Infallible;

use embedded_graphics::pixelcolor::BinaryColor;
use embedded_graphics::prelude::*;

/// Dev panel (Waveshare37) geometry — matches `board-h7a3`'s `Ssd167x<Waveshare37>`.
const WIDTH: u32 = 280;
const HEIGHT: u32 = 480;

/// A host `BinaryColor` framebuffer: `true` = black ink (`On`), `false` = white.
struct PreviewFb {
    px: Vec<bool>,
}

impl PreviewFb {
    fn new() -> Self {
        Self {
            px: vec![false; (WIDTH * HEIGHT) as usize],
        }
    }

    /// Save as an 8-bit grayscale PNG (`On` → 0 black, `Off` → 255 white).
    fn save_png(&self, path: &std::path::Path) -> Result<(), image::ImageError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut img = image::GrayImage::new(WIDTH, HEIGHT);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let on = self.px[(y * WIDTH + x) as usize];
                img.put_pixel(x, y, image::Luma([if on { 0 } else { 255 }]));
            }
        }
        img.save(path)
    }
}

impl OriginDimensions for PreviewFb {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for PreviewFb {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < WIDTH && (p.y as u32) < HEIGHT {
                self.px[(p.y as u32 * WIDTH + p.x as u32) as usize] = c == BinaryColor::On;
            }
        }
        Ok(())
    }
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "eink_preview.png".to_string());
    let path = std::path::PathBuf::from(&out);

    let mut fb = PreviewFb::new();
    // `draw_bringup_pattern` is Infallible against this framebuffer.
    match eink_content::draw_bringup_pattern(&mut fb) {
        Ok(()) => {}
        Err(e) => match e {},
    }
    fb.save_png(&path).expect("write preview PNG");

    println!(
        "eink preview ({WIDTH}x{HEIGHT}, Waveshare37) written to {}",
        path.display()
    );
}
