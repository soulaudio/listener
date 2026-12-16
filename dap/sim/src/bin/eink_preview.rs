//! `eink_preview` — renders the **shared** `eink_content` bring-up pattern (the same
//! one `board-h7a3` draws on the panel) at the dev panel's resolution (Waveshare37,
//! 280×480), so the e-ink content can be previewed on a PC in sync with the firmware.
//!
//! Two modes:
//! - default: writes the pattern in all four orientations (normal / mirror-X / flip-Y
//!   / rotate-180) as PNGs, so a mirrored/flipped physical panel can be matched to the
//!   exact transform.
//! - `--window` (needs `--features window`): opens a **live GUI window** (minifb) with
//!   an e-ink look; SPACE cycles orientation, ESC quits — flip it live until the window
//!   matches the panel to identify the transform.
//!
//! Invoked via `cargo xtask preview [--window] [out.png]`.
//!
//! Host tooling: `expect`/`?` on I/O is fine here (not embedded code).
#![allow(clippy::expect_used)]

use std::convert::Infallible;
use std::path::{Path, PathBuf};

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

    fn get(&self, x: u32, y: u32) -> bool {
        self.px[(y * WIDTH + x) as usize]
    }

    /// Save as an 8-bit grayscale PNG under `xf` (`On` → 0 black, `Off` → 255 white).
    fn save_png(&self, path: &Path, xf: Transform) -> Result<(), image::ImageError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut img = image::GrayImage::new(WIDTH, HEIGHT);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let (sx, sy) = xf.map(x, y);
                img.put_pixel(x, y, image::Luma([if self.get(sx, sy) { 0 } else { 255 }]));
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

/// Physical orientation — maps an output pixel back to a source pixel.
#[derive(Clone, Copy)]
enum Transform {
    Normal,
    MirrorX,
    FlipY,
    Rot180,
}

impl Transform {
    fn map(self, x: u32, y: u32) -> (u32, u32) {
        match self {
            Transform::Normal => (x, y),
            Transform::MirrorX => (WIDTH - 1 - x, y),
            Transform::FlipY => (x, HEIGHT - 1 - y),
            Transform::Rot180 => (WIDTH - 1 - x, HEIGHT - 1 - y),
        }
    }

    #[cfg(feature = "window")]
    fn next(self) -> Self {
        match self {
            Transform::Normal => Transform::MirrorX,
            Transform::MirrorX => Transform::FlipY,
            Transform::FlipY => Transform::Rot180,
            Transform::Rot180 => Transform::Normal,
        }
    }

    #[cfg(feature = "window")]
    fn name(self) -> &'static str {
        match self {
            Transform::Normal => "normal",
            Transform::MirrorX => "mirror_x",
            Transform::FlipY => "flip_y",
            Transform::Rot180 => "rot180",
        }
    }
}

/// Open a live GUI window showing the pattern; SPACE cycles orientation, ESC quits.
#[cfg(feature = "window")]
fn run_window(fb: &PreviewFb) {
    use minifb::{Key, KeyRepeat, Scale, Window, WindowOptions};

    let mut xf = Transform::Normal;
    let mut buf: Vec<u32> = vec![0x00FF_FFFF; (WIDTH * HEIGHT) as usize];
    let mut window = Window::new(
        "Soul Audio e-ink preview",
        WIDTH as usize,
        HEIGHT as usize,
        WindowOptions {
            scale: Scale::X2,
            ..WindowOptions::default()
        },
    )
    .expect("open preview window");
    window.set_target_fps(30);

    let mut dirty = true;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        if window.is_key_pressed(Key::Space, KeyRepeat::No) {
            xf = xf.next();
            dirty = true;
        }
        if dirty {
            for y in 0..HEIGHT {
                for x in 0..WIDTH {
                    let (sx, sy) = xf.map(x, y);
                    buf[(y * WIDTH + x) as usize] = if fb.get(sx, sy) { 0 } else { 0x00FF_FFFF };
                }
            }
            window.set_title(&format!(
                "Soul Audio e-ink preview — {}  (SPACE: cycle, ESC: quit)",
                xf.name()
            ));
            dirty = false;
        }
        window
            .update_with_buffer(&buf, WIDTH as usize, HEIGHT as usize)
            .expect("update window");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let want_window = args.iter().any(|a| a == "--window");
    let base = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .cloned()
        .unwrap_or_else(|| "eink_preview.png".to_string());

    let mut fb = PreviewFb::new();
    // `draw_bringup_pattern` is Infallible against this framebuffer.
    match eink_content::draw_bringup_pattern(&mut fb) {
        Ok(()) => {}
        Err(e) => match e {},
    }

    if want_window {
        #[cfg(feature = "window")]
        {
            run_window(&fb);
            return;
        }
        #[cfg(not(feature = "window"))]
        {
            eprintln!(
                "--window needs the `window` feature:\n  \
                 cargo run -p dap-sim --bin eink_preview --features window -- --window"
            );
            return;
        }
    }

    // Default: dump all four orientations so a flipped panel can be matched exactly.
    let base = PathBuf::from(&base);
    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("eink_preview")
        .to_string();
    let dir = base.parent().map_or_else(PathBuf::new, Path::to_path_buf);

    println!("eink preview ({WIDTH}x{HEIGHT}, Waveshare37) — 4 orientations:");
    for (name, xf) in [
        ("normal", Transform::Normal),
        ("mirror_x", Transform::MirrorX),
        ("flip_y", Transform::FlipY),
        ("rot180", Transform::Rot180),
    ] {
        let path = dir.join(format!("{stem}_{name}.png"));
        fb.save_png(&path, xf).expect("write preview PNG");
        println!("  {name:9} -> {}", path.display());
    }
    println!("(or a live window: cargo xtask preview --window)");
}
