//! `iconcheck` — render the content-header action glyphs large, normal + selected,
//! for 1:1 comparison against the reference. `cargo run -p dap-sim --bin iconcheck`
//! writes `dap/target/iconcheck.png` (top row = normal/muted, bottom = selected).
#![allow(clippy::expect_used)]

use std::path::PathBuf;

use embedded_graphics::pixelcolor::{Gray4, GrayColor};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

use eink_ui::widgets::Glyph;
use eink_ui::{Icon, Role, Theme, Widget};

const SZ: u32 = 72;
const PAD: u32 = 28;
const GLYPHS: [Glyph; 4] = [Glyph::Grid, Glyph::Sort, Glyph::Search, Glyph::Shuffle];

struct Fb {
    w: u32,
    h: u32,
    px: Vec<Gray4>,
}
impl Fb {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            px: vec![Gray4::WHITE; (w * h) as usize],
        }
    }
    fn save(&self, path: &std::path::Path) {
        let mut img = image::GrayImage::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let l = self.px[(y * self.w + x) as usize].luma();
                img.put_pixel(x, y, image::Luma([l.saturating_mul(17)]));
            }
        }
        img.save(path).expect("save png");
    }
}
impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }
}
impl DrawTarget for Fb {
    type Color = Gray4;
    type Error = core::convert::Infallible;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Gray4>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < self.w && (p.y as u32) < self.h {
                self.px[(p.y as u32 * self.w + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .map_or_else(|| PathBuf::from("dap/target/iconcheck.png"), PathBuf::from);
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let cols = GLYPHS.len() as u32;
    let w = PAD + cols * (SZ + PAD);
    let h = PAD + 2 * (SZ + PAD);
    let mut fb = Fb::new(w, h);
    let theme = Theme::default();
    for (i, g) in GLYPHS.iter().enumerate() {
        let x = (PAD + i as u32 * (SZ + PAD)) as i32;
        // Top row: the normal (muted) glyph, as it appears in the header.
        Icon::new(*g, SZ)
            .role(Role::Muted)
            .draw(
                &mut fb,
                Rectangle::new(Point::new(x, PAD as i32), Size::new(SZ, SZ)),
                &theme,
            )
            .expect("draw");
        // Bottom row: the focused/selected (inverted chip) variant.
        Icon::new(*g, SZ)
            .selected(true)
            .draw(
                &mut fb,
                Rectangle::new(Point::new(x, (PAD * 2 + SZ) as i32), Size::new(SZ, SZ)),
                &theme,
            )
            .expect("draw");
    }
    fb.save(&out);
    println!("iconcheck: wrote {}", out.display());
}
