//! `gallery` — render every DAP screen with sample data to a self-contained HTML
//! page for visual review, no hardware required. Run via `cargo xtask gallery`.
//!
//! Each screen is rendered through the *same* `dap_core::screens` code the
//! firmware runs, into a 280×480 `Gray4` framebuffer (the real Waveshare 3.7"
//! panel geometry), converted to a PNG and inlined as a base64 `data:` URI so the
//! output is one portable file (opens in any browser; publishable as-is).
//!
//! Host tooling: `expect`/`?` on I/O is fine here (not embedded code).
#![allow(clippy::expect_used)]

use std::io::Cursor;
use std::path::PathBuf;

use embedded_graphics::pixelcolor::{Gray4, GrayColor};
use embedded_graphics::prelude::*;

use dap_core::i18n::{self, Lang};
use dap_core::nav::Screen;
use dap_core::screens::health::{self, HealthView};
use dap_core::screens::loading;
use dap_core::screens::menu::{self, MenuView};
use dap_core::screens::now_playing::{self, NowPlayingView};

/// Real Waveshare 3.7" panel geometry (matches `board-h7a3`'s `display::{W,H}`).
const W: u32 = 280;
const H: u32 = 480;

/// A host `Gray4` framebuffer: `px[y*W + x]`, white (paper) by default.
struct Fb {
    px: Vec<Gray4>,
}

impl Fb {
    fn new() -> Self {
        Self {
            px: vec![Gray4::WHITE; (W * H) as usize],
        }
    }

    /// 8-bit grayscale image (`luma * 17` maps the 16 Gray4 levels onto 0..=255).
    fn to_gray_image(&self) -> image::GrayImage {
        let mut img = image::GrayImage::new(W, H);
        for y in 0..H {
            for x in 0..W {
                let l4 = self.px[(y * W + x) as usize].luma(); // 0..=15
                img.put_pixel(x, y, image::Luma([l4.saturating_mul(17)]));
            }
        }
        img
    }

    /// Encode as a `data:image/png;base64,…` URI.
    fn to_data_uri(&self) -> String {
        let mut png = Vec::new();
        self.to_gray_image()
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("encode PNG");
        format!("data:image/png;base64,{}", base64(&png))
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for Fb {
    type Color = Gray4;
    type Error = core::convert::Infallible;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.px[(p.y as u32 * W + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

/// One screen to show in the gallery.
#[derive(Clone, Copy)]
enum Shot {
    Loading,
    Menu,
    NowPlaying,
    HealthFailed,
    HealthDegraded,
}

impl Shot {
    const ALL: [Shot; 5] = [
        Shot::Loading,
        Shot::Menu,
        Shot::NowPlaying,
        Shot::HealthFailed,
        Shot::HealthDegraded,
    ];

    fn title(self) -> &'static str {
        match self {
            Shot::Loading => "Loading",
            Shot::Menu => "Menu / sidebar",
            Shot::NowPlaying => "Now Playing",
            Shot::HealthFailed => "Healthcheck — failed",
            Shot::HealthDegraded => "Healthcheck — degraded",
        }
    }

    /// Filename-safe slug for the standalone PNG dump.
    fn slug(self) -> &'static str {
        match self {
            Shot::Loading => "loading",
            Shot::Menu => "menu",
            Shot::NowPlaying => "now_playing",
            Shot::HealthFailed => "health_failed",
            Shot::HealthDegraded => "health_degraded",
        }
    }

    /// Render this screen with representative sample data into a fresh frame.
    fn render(self) -> Fb {
        let mut d = Fb::new();
        match self {
            Shot::Loading => loading::render(&mut d).expect("loading render"),
            Shot::Menu => {
                let view = MenuView {
                    selected: 1,
                    active_tab: Screen::Albums,
                    now_playing: "Golden Hour",
                    playing: true,
                };
                menu::render(&mut d, &view).expect("menu render");
            }
            Shot::NowPlaying => {
                let view = NowPlayingView {
                    title: "Golden Hour",
                    elapsed_s: 73,
                    total_s: 212,
                    volume: 0.60,
                    battery_permille: 820,
                    playing: true,
                };
                now_playing::render(&mut d, &view).expect("now_playing render");
            }
            Shot::HealthFailed => {
                let view = HealthView {
                    code: "E-STORAGE-02",
                    failed: true,
                };
                health::render(&mut d, &view).expect("health render");
            }
            Shot::HealthDegraded => {
                let view = HealthView {
                    code: "E-DISPLAY-01",
                    failed: false,
                };
                health::render(&mut d, &view).expect("health render");
            }
        }
        d
    }
}

/// The languages to render. English only for now; `de`/`es` land with the
/// Latin-1 font switch (see the gallery notes).
const LANGS: [(Lang, &str, &str); 1] = [(Lang::En, "en", "English")];

fn main() {
    let out = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .map_or_else(
            || PathBuf::from("dap/target/gallery/soul-dap-screens.html"),
            PathBuf::from,
        );
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let mut cards = String::new();
    for (lang, code, label) in LANGS {
        i18n::set_lang(lang);
        for shot in Shot::ALL {
            let fb = shot.render();
            let uri = fb.to_data_uri();
            // Also dump a standalone PNG next to the HTML (quick visual diffs).
            let png = out.with_file_name(format!("{}_{code}.png", shot.slug()));
            let _ = fb.to_gray_image().save(&png);
            cards.push_str(&format!(
                "<figure class=\"card\">\
                   <div class=\"panel\"><img alt=\"{title} ({label})\" src=\"{uri}\"></div>\
                   <figcaption><span class=\"name\">{title}</span>\
                     <span class=\"lang\">{code}</span></figcaption>\
                 </figure>",
                title = shot.title(),
                label = label,
                code = code,
                uri = uri,
            ));
        }
    }

    let html = page(&cards);
    std::fs::write(&out, html).expect("write gallery html");
    println!("gallery: wrote {}", out.display());
    println!("open it in a browser (Chromium): {}", out.display());
}

/// The gallery page as **body content** (no `<!doctype>`/`<html>`/`<head>`/`<body>`
/// wrapper): self-contained and theme-aware, it opens directly in a browser and is
/// publishable as-is. Styles + `<title>` lead; the host wraps the rest.
fn page(cards: &str) -> String {
    format!(
        "<title>Soul Audio DAP — screen gallery</title><style>{CSS}</style>\
         <header><h1>Soul Audio DAP — screens</h1>\
         <p>Every screen rendered through the firmware's own <code>dap_core::screens</code> \
         code at the real 280×480 panel size, with sample data. No hardware involved.</p></header>\
         <main class=\"grid\">{cards}</main>\
         <footer>Regenerate: <code>cargo xtask gallery</code></footer>",
    )
}

/// Page styles: responsive card grid, light/dark aware, each panel framed like the device.
const CSS: &str = "
:root,:root[data-theme=light]{--bg:#f4f5f7;--fg:#1a1c20;--muted:#6b7280;--card:#fff;--line:#e3e6ea;--bezel:#2a2d33;}
@media (prefers-color-scheme:dark){:root{--bg:#121316;--fg:#e8eaed;--muted:#9aa0a8;--card:#1c1e22;--line:#2c2f35;--bezel:#000;}}
:root[data-theme=dark]{--bg:#121316;--fg:#e8eaed;--muted:#9aa0a8;--card:#1c1e22;--line:#2c2f35;--bezel:#000;}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.5 system-ui,-apple-system,Segoe UI,Roboto,sans-serif}
header,footer{padding:24px clamp(16px,4vw,40px)}
header h1{margin:0 0 6px;font-size:clamp(20px,3vw,28px);letter-spacing:-.02em}
header p{margin:0;color:var(--muted);max-width:60ch}
footer{color:var(--muted);border-top:1px solid var(--line);margin-top:16px}
code{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:.9em;background:var(--line);padding:1px 5px;border-radius:5px}
.grid{display:grid;gap:clamp(16px,2.5vw,28px);padding:8px clamp(16px,4vw,40px) 8px;
  grid-template-columns:repeat(auto-fill,minmax(220px,1fr))}
.card{margin:0;background:var(--card);border:1px solid var(--line);border-radius:14px;padding:14px;
  display:flex;flex-direction:column;gap:12px;box-shadow:0 1px 2px rgba(0,0,0,.04)}
.panel{background:var(--bezel);border-radius:14px;padding:10px;display:flex;justify-content:center}
.panel img{width:100%;max-width:280px;height:auto;image-rendering:pixelated;
  border-radius:4px;background:#fff;aspect-ratio:280/480}
figcaption{display:flex;align-items:center;justify-content:space-between;gap:8px}
.name{font-weight:600}
.lang{color:var(--muted);text-transform:uppercase;font-size:.72em;letter-spacing:.06em;
  border:1px solid var(--line);border-radius:999px;padding:2px 8px}
";

/// Minimal base64 (standard alphabet, padded) — avoids a dependency for one call site.
fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(A[(n >> 18 & 63) as usize] as char);
        out.push(A[(n >> 12 & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            A[(n >> 6 & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            A[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
