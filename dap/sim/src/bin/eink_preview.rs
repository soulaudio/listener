//! `eink_preview` — e-ink **emulator** + preview. Renders either the real
//! `now_playing` UI (dap-core, with data) or the bring-up pattern, at the panel
//! resolution, into a live GUI window (minifb) with an e-ink look — or to PNGs.
//!
//! Modes (invoked via `cargo xtask preview [...]`):
//! - `--window` : live window; SPACE cycles orientation, ESC quits. The current
//!   orientation is written to `%TEMP%/soul_eink_orientation.txt` each change (so
//!   tooling can read the selection without relying on the window title).
//! - `--ui`     : render the real `now_playing` screen (800×480 Gray4) instead of the
//!   bring-up pattern (280×480 mono).
//! - default    : write the four orientation PNGs.
//!
//! Host tooling: `expect`/`?` on I/O is fine here (not embedded code).
#![allow(clippy::expect_used)]

use std::convert::Infallible;
use std::path::{Path, PathBuf};

use embedded_graphics::pixelcolor::{BinaryColor, GrayColor};
use embedded_graphics::prelude::*;

use dap_core::screens::now_playing::{self, NowPlayingView};
use dap_sim::SimDisplay;

/// A grayscale frame: `lum[y*w + x]` in `0..=255` (0 = black ink, 255 = white paper).
struct Frame {
    w: u32,
    h: u32,
    lum: Vec<u8>,
}

impl Frame {
    fn get(&self, x: u32, y: u32) -> u8 {
        self.lum[(y * self.w + x) as usize]
    }

    /// Save as an 8-bit grayscale PNG under orientation `xf`.
    fn save_png(&self, path: &Path, xf: Transform) -> Result<(), image::ImageError> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut img = image::GrayImage::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let (sx, sy) = xf.map(self.w, self.h, x, y);
                img.put_pixel(x, y, image::Luma([self.get(sx, sy)]));
            }
        }
        img.save(path)
    }
}

/// Mono framebuffer for the bring-up pattern.
struct BinFb {
    w: u32,
    h: u32,
    px: Vec<bool>,
}
impl BinFb {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            px: vec![false; (w * h) as usize],
        }
    }
}
impl OriginDimensions for BinFb {
    fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }
}
impl DrawTarget for BinFb {
    type Color = BinaryColor;
    type Error = Infallible;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < self.w && (p.y as u32) < self.h {
                self.px[(p.y as u32 * self.w + p.x as u32) as usize] = c == BinaryColor::On;
            }
        }
        Ok(())
    }
}

/// Render the bring-up pattern (Waveshare37 280×480 mono) to a grayscale frame —
/// matches what `board-h7a3` currently draws on the panel.
fn render_pattern() -> Frame {
    let (w, h) = (280u32, 480u32);
    let mut fb = BinFb::new(w, h);
    match eink_content::draw_bringup_pattern(&mut fb) {
        Ok(()) => {}
        Err(e) => match e {},
    }
    Frame {
        w,
        h,
        lum: fb.px.iter().map(|&on| if on { 0 } else { 255 }).collect(),
    }
}

/// Render the real `now_playing` UI (production 800×480 Gray4) to a grayscale frame —
/// the same dap-core screen code the firmware runs, with sample data.
fn render_ui() -> Frame {
    let (w, h) = (800u32, 480u32);
    let mut d = SimDisplay::new();
    let view = NowPlayingView {
        title: "Golden Hour",
        elapsed_s: 73,
        total_s: 212,
        volume: 0.60,
        battery_permille: 820,
        playing: true,
        time: "14:30",
    };
    now_playing::render(&mut d, &view).expect("now_playing render");
    let mut lum = vec![255u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let l4 = d.pixel(x, y).map_or(0xF, |p| p.luma()); // 0..=15
            lum[(y * w + x) as usize] = l4 * 17; // -> 0..=255 (15*17 == 255)
        }
    }
    Frame { w, h, lum }
}

#[derive(Clone, Copy)]
enum Transform {
    Normal,
    MirrorX,
    FlipY,
    Rot180,
}
impl Transform {
    fn map(self, w: u32, h: u32, x: u32, y: u32) -> (u32, u32) {
        match self {
            Transform::Normal => (x, y),
            Transform::MirrorX => (w - 1 - x, y),
            Transform::FlipY => (x, h - 1 - y),
            Transform::Rot180 => (w - 1 - x, h - 1 - y),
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
    #[cfg(feature = "window")]
    fn next(self) -> Self {
        match self {
            Transform::Normal => Transform::MirrorX,
            Transform::MirrorX => Transform::FlipY,
            Transform::FlipY => Transform::Rot180,
            Transform::Rot180 => Transform::Normal,
        }
    }
}

/// Write the current orientation to a temp file (and stdout) so tooling can read the
/// live selection without the window title.
#[cfg(feature = "window")]
fn write_status(xf: Transform) {
    let path = std::env::temp_dir().join("soul_eink_orientation.txt");
    let _ = std::fs::write(path, xf.name());
    println!("orientation={}", xf.name());
}

/// Open a live GUI window; SPACE cycles orientation, ESC quits.
#[cfg(feature = "window")]
fn run_window(frame: &Frame) {
    use minifb::{Key, KeyRepeat, Scale, Window, WindowOptions};

    let (w, h) = (frame.w as usize, frame.h as usize);
    let mut xf = Transform::Normal;
    let mut buf = vec![0x00FF_FFFFu32; w * h];
    let mut window = Window::new(
        "Soul Audio e-ink emulator",
        w,
        h,
        WindowOptions {
            scale: Scale::X2,
            ..WindowOptions::default()
        },
    )
    .expect("open window");
    window.set_target_fps(30);
    write_status(xf);

    let mut dirty = true;
    while window.is_open() && !window.is_key_down(Key::Escape) {
        if window.is_key_pressed(Key::Space, KeyRepeat::No) {
            xf = xf.next();
            write_status(xf);
            dirty = true;
        }
        if dirty {
            for y in 0..frame.h {
                for x in 0..frame.w {
                    let (sx, sy) = xf.map(frame.w, frame.h, x, y);
                    let g = u32::from(frame.get(sx, sy));
                    buf[(y * frame.w + x) as usize] = (g << 16) | (g << 8) | g;
                }
            }
            window.set_title(&format!(
                "Soul Audio e-ink emulator — {} (SPACE: cycle, ESC: quit)",
                xf.name()
            ));
            dirty = false;
        }
        window
            .update_with_buffer(&buf, w, h)
            .expect("update window");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let want_window = args.iter().any(|a| a == "--window");
    let ui = args.iter().any(|a| a == "--ui");
    let base = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .cloned()
        .unwrap_or_else(|| "eink_preview.png".to_string());

    let frame = if ui { render_ui() } else { render_pattern() };

    if want_window {
        #[cfg(feature = "window")]
        {
            run_window(&frame);
            return;
        }
        #[cfg(not(feature = "window"))]
        {
            eprintln!("--window needs the window feature: cargo xtask preview --window");
            return;
        }
    }

    // Default: dump the four orientation PNGs.
    let base = PathBuf::from(&base);
    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("eink_preview")
        .to_string();
    let dir = base.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    println!("eink preview ({}x{}) — 4 orientations:", frame.w, frame.h);
    for (name, xf) in [
        ("normal", Transform::Normal),
        ("mirror_x", Transform::MirrorX),
        ("flip_y", Transform::FlipY),
        ("rot180", Transform::Rot180),
    ] {
        let path = dir.join(format!("{stem}_{name}.png"));
        frame.save_png(&path, xf).expect("write preview PNG");
        println!("  {name:9} -> {}", path.display());
    }
}
