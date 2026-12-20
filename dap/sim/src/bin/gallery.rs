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
use std::path::{Path, PathBuf};

use embedded_graphics::pixelcolor::{Gray4, GrayColor};
use embedded_graphics::prelude::*;

use dap_core::i18n;
use dap_core::library::{Axis, FixtureLibrary, Library};
use dap_core::screens::browse::{self, BrowseView};
use dap_core::screens::grid::{self, GridView};
use dap_core::screens::health::{self, HealthView};
use dap_core::screens::home::{self, HomeView};
use dap_core::screens::loading;
use dap_core::screens::now_playing::{self, NowPlayingView};
use dap_core::screens::settings;
use dap_sim::RealLibrary;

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
    Home,
    Albums,
    Songs,
    Artists,
    Playlists,
    Genres,
    NowPlaying,
    Settings,
    HealthFailed,
    HealthDegraded,
}

impl Shot {
    const ALL: [Shot; 11] = [
        Shot::Loading,
        Shot::Home,
        Shot::Albums,
        Shot::Songs,
        Shot::Artists,
        Shot::Playlists,
        Shot::Genres,
        Shot::NowPlaying,
        Shot::Settings,
        Shot::HealthFailed,
        Shot::HealthDegraded,
    ];

    fn title(self) -> &'static str {
        match self {
            Shot::Loading => "Loading",
            Shot::Home => "Home",
            Shot::Albums => "Albums",
            Shot::Songs => "Songs",
            Shot::Artists => "Artists",
            Shot::Playlists => "Playlists",
            Shot::Genres => "Genres",
            Shot::NowPlaying => "Now Playing",
            Shot::Settings => "Settings",
            Shot::HealthFailed => "Healthcheck — failed",
            Shot::HealthDegraded => "Healthcheck — degraded",
        }
    }

    /// Filename-safe slug for the standalone PNG dump.
    fn slug(self) -> &'static str {
        match self {
            Shot::Loading => "loading",
            Shot::Home => "home",
            Shot::Albums => "albums",
            Shot::Songs => "songs",
            Shot::Artists => "artists",
            Shot::Playlists => "playlists",
            Shot::Genres => "genres",
            Shot::NowPlaying => "now_playing",
            Shot::Settings => "settings",
            Shot::HealthFailed => "health_failed",
            Shot::HealthDegraded => "health_degraded",
        }
    }

    /// Render this screen with representative sample data into a fresh frame.
    fn render(self, lib: &dyn Library, real: Option<&RealLibrary>) -> Fb {
        let mut d = Fb::new();
        match self {
            Shot::Loading => loading::render(&mut d).expect("loading render"),
            Shot::Home => {
                let (track, album, artist, cover) = now_playing_sample(real, 72);
                let view = HomeView {
                    time: "12:47 AM",
                    battery_permille: 820,
                    playing: true,
                    track_title: track,
                    album,
                    artist,
                    cover,
                    selected: 0,
                };
                home::render(&mut d, &view).expect("home render");
            }
            Shot::Albums => {
                browse::render(
                    &mut d,
                    &BrowseView {
                        axis: Axis::Albums,
                        library: lib,
                        selected: 1,
                        scroll: 0,
                        covers: true,
                        header_focus: None,
                    },
                )
                .expect("browse render");
            }
            Shot::Songs => {
                browse::render(
                    &mut d,
                    &BrowseView {
                        axis: Axis::Songs,
                        library: lib,
                        selected: 2,
                        scroll: 0,
                        covers: false,
                        header_focus: None,
                    },
                )
                .expect("browse render");
            }
            Shot::Artists => {
                grid::render(
                    &mut d,
                    &GridView {
                        axis: Axis::Artists,
                        library: lib,
                        selected: 1,
                        scroll: 0,
                        header_focus: None,
                    },
                )
                .expect("grid render");
            }
            Shot::Playlists => {
                browse::render(
                    &mut d,
                    &BrowseView {
                        axis: Axis::Playlists,
                        library: lib,
                        selected: 2,
                        scroll: 0,
                        covers: false,
                        header_focus: None,
                    },
                )
                .expect("browse render");
            }
            Shot::Genres => {
                grid::render(
                    &mut d,
                    &GridView {
                        axis: Axis::Genres,
                        library: lib,
                        selected: 1,
                        scroll: 0,
                        header_focus: None,
                    },
                )
                .expect("grid render");
            }
            Shot::NowPlaying => {
                let (track, album, artist, cover) = now_playing_sample(real, 248);
                let view = NowPlayingView {
                    title: track,
                    album,
                    artist,
                    cover,
                    elapsed_s: 162,
                    total_s: 335,
                };
                now_playing::render(&mut d, &view).expect("now_playing render");
            }
            Shot::Settings => {
                settings::render(&mut d).expect("settings render");
            }
            Shot::HealthFailed => {
                let view = HealthView {
                    code: "E-STO-01",
                    failed: true,
                };
                health::render(&mut d, &view).expect("health render");
            }
            Shot::HealthDegraded => {
                let view = HealthView {
                    code: "E-DEC-03",
                    failed: false,
                };
                health::render(&mut d, &view).expect("health render");
            }
        }
        d
    }
}

/// Now-playing data for the Home / Now-Playing mockups: the real library's first
/// song (with its cover at `px`) when available, else fixed sample text.
fn now_playing_sample(real: Option<&RealLibrary>, px: u32) -> (&str, &str, &str, Option<&[u8]>) {
    match real.and_then(|r| r.now_playing(px)) {
        Some((track, album, artist, cover)) => (track, album, artist, Some(cover)),
        None => (
            "Alpaca Mountain",
            "The Rabbit That Hunts Tigers",
            "Yin Yin",
            None,
        ),
    }
}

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

    // Real albums/artists/covers from the music library if present (read-only);
    // otherwise the baked fixture placeholders.
    let real = RealLibrary::load(Path::new("E:/audio-library"));
    let fixture = FixtureLibrary;
    let lib: &dyn Library = match &real {
        Some(r) => {
            println!("gallery: real covers from E:/audio-library");
            r
        }
        None => {
            println!("gallery: E:/audio-library not found; using fixture placeholders");
            &fixture
        }
    };

    let mut cards = String::new();
    for &lang in i18n::ALL_LANGS {
        i18n::set_lang(lang);
        let code = lang.code();
        let label = lang.label();
        for shot in Shot::ALL {
            let fb = shot.render(lib, real.as_ref());
            let uri = fb.to_data_uri();
            // Also dump a standalone PNG next to the HTML (quick visual diffs).
            let png = out.with_file_name(format!("{}_{code}.png", shot.slug()));
            let _ = fb.to_gray_image().save(&png);
            cards.push_str(&format!(
                "<figure>\
                   <img alt=\"{title} ({label})\" src=\"{uri}\">\
                   <figcaption>{title} <span class=\"lang\">{code}</span></figcaption>\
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

/// Page styles: a plain responsive grid — each cell is just the image with its
/// caption underneath, no card chrome. Light/dark aware.
const CSS: &str = "
:root,:root[data-theme=light]{--bg:#e9ebee;--fg:#1a1c20;--muted:#6b7280;--line:#d7dade;}
@media (prefers-color-scheme:dark){:root{--bg:#121316;--fg:#e8eaed;--muted:#9aa0a8;--line:#2c2f35;}}
:root[data-theme=dark]{--bg:#121316;--fg:#e8eaed;--muted:#9aa0a8;--line:#2c2f35;}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.5 system-ui,-apple-system,Segoe UI,Roboto,sans-serif}
header,footer{padding:24px clamp(16px,4vw,40px)}
header h1{margin:0 0 6px;font-size:clamp(20px,3vw,28px);letter-spacing:-.02em}
header p{margin:0;color:var(--muted);max-width:60ch}
footer{color:var(--muted);border-top:1px solid var(--line);margin-top:16px}
code{font-family:ui-monospace,SFMono-Regular,Menlo,monospace;font-size:.9em}
.grid{display:grid;gap:clamp(20px,3vw,34px);padding:8px clamp(16px,4vw,40px) 24px;
  grid-template-columns:repeat(auto-fill,minmax(200px,1fr))}
figure{margin:0;display:flex;flex-direction:column;gap:8px}
img{width:100%;max-width:280px;height:auto;image-rendering:pixelated;aspect-ratio:280/480}
figcaption{color:var(--fg);font-size:.92em}
figcaption .lang{color:var(--muted);text-transform:uppercase;font-size:.85em;letter-spacing:.04em}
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
