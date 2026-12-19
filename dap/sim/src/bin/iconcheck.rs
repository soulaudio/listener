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

const GLYPHS: [Glyph; 4] = [Glyph::Grid, Glyph::Sort, Glyph::Search, Glyph::Shuffle];
/// `(size, selected)` rows: the real header size (18) and a large detail size (72),
/// each normal then selected — so the small appearance is comparable 1:1 to the
/// reference and the selection chip (drawn around the glyph) is visible.
const ROWS: [(u32, bool); 4] = [(18, false), (18, true), (72, false), (72, true)];
/// Cell box per icon — generous enough to hold a 72px glyph plus its inflated
/// selection chip without touching neighbours.
const CELL: u32 = 120;
const MARGIN: u32 = 20;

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
    let w = MARGIN + cols * CELL;
    let h = MARGIN + ROWS.len() as u32 * CELL;
    let mut fb = Fb::new(w, h);
    let theme = Theme::default();
    for (r, (sz, sel)) in ROWS.iter().enumerate() {
        let cy = MARGIN + r as u32 * CELL;
        for (i, g) in GLYPHS.iter().enumerate() {
            let cx = MARGIN + i as u32 * CELL;
            // Centre the icon in its cell so the inflated selection chip has room.
            let ox = (cx + (CELL - sz) / 2) as i32;
            let oy = (cy + (CELL - sz) / 2) as i32;
            Icon::new(*g, *sz)
                .role(Role::Muted)
                .selected(*sel)
                .draw(
                    &mut fb,
                    Rectangle::new(Point::new(ox, oy), Size::new(*sz, *sz)),
                    &theme,
                )
                .expect("draw");
        }
    }
    fb.save(&out);
    println!("iconcheck: wrote {}", out.display());
}
