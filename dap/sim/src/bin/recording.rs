//! `recording` — a *screen recording* of the DAP UI navigating + scrolling the
//! library, as a self-contained local HTML player. No hardware, no network, not a
//! hosted artifact: it renders a scripted session (land on Home → scroll the album
//! list → Artists grid → Songs → Now Playing → Settings) through the firmware's own
//! `dap_core::screens` code into real 280×480 `Gray4` frames, inlines each as a
//! base64 PNG, and emits one HTML file that plays them back like a video (autoplay,
//! scrub, speed), paced to the real e-ink refresh cadence.
//!
//! Run: `cargo run -p dap-sim --bin recording [out.html]`
//! (defaults to `dap/target/recording/soul-ui-recording.html`). Open the file in a
//! browser, or serve the folder locally.
//!
//! Host tooling: `expect`/`?` on I/O is fine here (not embedded code).
#![allow(clippy::expect_used)]

use std::io::Cursor;
use std::path::{Path, PathBuf};

use embedded_graphics::pixelcolor::{Gray4, GrayColor};
use embedded_graphics::prelude::*;

use dap_core::library::{Axis, FixtureLibrary, Library};
use dap_core::screens::browse::{self, BrowseView};
use dap_core::screens::grid::{self, GridView};
use dap_core::screens::home::{self, HomeView};
use dap_core::screens::now_playing::{self, NowPlayingView};
use dap_core::screens::settings;
use dap_sim::RealLibrary;

/// Real Waveshare 3.7" panel geometry (matches `board-h7a3`'s `display::{W,H}`).
const W: u32 = 280;
const H: u32 = 480;

/// Visible rows in a browse/grid window — mirrors `screens::browse::WINDOW`.
const WINDOW: usize = 8;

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

    fn to_png(&self) -> Vec<u8> {
        let mut png = Vec::new();
        self.to_gray_image()
            .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
            .expect("encode PNG");
        png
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

/// Scroll offset that keeps `cursor` visible — the same logic as
/// `dap_core::app::scroll_to_show`, inlined (it is private to the firmware crate).
fn scroll_to_show(cursor: usize, scroll: usize, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let mut s = scroll;
    if cursor < s {
        s = cursor;
    } else if cursor >= s + WINDOW {
        s = cursor + 1 - WINDOW;
    }
    s.min(count.saturating_sub(WINDOW))
}

/// Now-playing data for Home / Now-Playing: the real library's first song (with
/// its cover at `px`) when available, else fixed sample text.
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

/// One played-back frame: the image, the on-screen caption, and how long to hold it
/// (ms, at 1× — a scroll step ≈ one 300 ms partial refresh; a screen change holds
/// longer, like a full refresh settling).
struct Frame {
    png: Vec<u8>,
    cap: String,
    hold: u32,
}

const STEP_MS: u32 = 340; // one scroll step ≈ one partial refresh
const LAND_MS: u32 = 1100; // arriving on a screen (a full refresh + a beat to read)

// Home's nav rows are fixed; the library only drives the lists Home opens into.
fn render_home(real: Option<&RealLibrary>, selected: usize) -> Fb {
    let mut d = Fb::new();
    let (track, album, artist, cover) = now_playing_sample(real, 72);
    home::render(
        &mut d,
        &HomeView {
            time: "12:47 AM",
            battery_permille: 820,
            playing: true,
            track_title: track,
            album,
            artist,
            cover,
            selected,
        },
    )
    .expect("home render");
    d
}

fn render_browse(
    lib: &dyn Library,
    axis: Axis,
    selected: usize,
    scroll: usize,
    covers: bool,
    header_focus: Option<usize>,
) -> Fb {
    let mut d = Fb::new();
    browse::render(
        &mut d,
        &BrowseView {
            axis,
            library: lib,
            selected,
            scroll,
            covers,
            header_focus,
        },
    )
    .expect("browse render");
    d
}

fn render_grid(
    lib: &dyn Library,
    axis: Axis,
    selected: usize,
    scroll: usize,
    header_focus: Option<usize>,
) -> Fb {
    let mut d = Fb::new();
    grid::render(
        &mut d,
        &GridView {
            axis,
            library: lib,
            selected,
            scroll,
            header_focus,
        },
    )
    .expect("grid render");
    d
}

fn render_now_playing(real: Option<&RealLibrary>, elapsed_s: u32) -> Fb {
    let mut d = Fb::new();
    let (track, album, artist, cover) = now_playing_sample(real, 248);
    now_playing::render(
        &mut d,
        &NowPlayingView {
            title: track,
            album,
            artist,
            cover,
            elapsed_s,
            total_s: 335,
        },
    )
    .expect("now_playing render");
    d
}

fn render_settings() -> Fb {
    let mut d = Fb::new();
    settings::render(&mut d).expect("settings render");
    d
}

/// Push a browse/grid scroll sequence: cursor 0..`steps`, the window following, each
/// step one frame. `grid` selects the grid renderer (Artists/Genres) over browse.
#[allow(clippy::too_many_arguments)]
fn scroll_phase(
    frames: &mut Vec<Frame>,
    lib: &dyn Library,
    axis: Axis,
    label: &str,
    covers: bool,
    grid_screen: bool,
    steps: usize,
) {
    let count = lib.count(axis);
    let steps = steps.min(count.max(1));
    let mut scroll = 0usize;
    for sel in 0..steps {
        scroll = scroll_to_show(sel, scroll, count);
        let fb = if grid_screen {
            render_grid(lib, axis, sel, scroll, None)
        } else {
            render_browse(lib, axis, sel, scroll, covers, None)
        };
        frames.push(Frame {
            png: fb.to_png(),
            cap: label.to_string(),
            // Linger on the first (arrival) frame, then scroll at the partial cadence.
            hold: if sel == 0 { LAND_MS } else { STEP_MS },
        });
    }
}

fn still(frames: &mut Vec<Frame>, fb: Fb, cap: &str, hold: u32) {
    frames.push(Frame {
        png: fb.to_png(),
        cap: cap.to_string(),
        hold,
    });
}

/// The scripted navigation session.
fn build_session(lib: &dyn Library, real: Option<&RealLibrary>) -> Vec<Frame> {
    let mut f: Vec<Frame> = Vec::new();

    // Land on Home.
    still(&mut f, render_home(real, 0), "Home", LAND_MS + 400);

    // Browse + scroll the album list (cover thumbnails).
    scroll_phase(
        &mut f,
        lib,
        Axis::Albums,
        "Albums — scrolling",
        true,
        false,
        16,
    );

    // Reach the header toolbar (long-press, or scroll up past the top row) and step
    // through the action icons — each drawn selected as an inverted chip.
    for icon in 0..4usize {
        let fb = render_browse(lib, Axis::Albums, 0, 0, true, Some(icon));
        f.push(Frame {
            png: fb.to_png(),
            cap: "Header toolbar — Grid · Sort · Search · Shuffle".into(),
            hold: STEP_MS * 2,
        });
    }

    // Over to the Artists grid, scroll a few rows.
    scroll_phase(&mut f, lib, Axis::Artists, "Artists", false, true, 10);

    // The all-songs list (text-first, no thumbnails).
    scroll_phase(
        &mut f,
        lib,
        Axis::Songs,
        "Songs — scrolling",
        false,
        false,
        12,
    );

    // Open Now Playing, let the progress tick a couple of beats.
    still(&mut f, render_now_playing(real, 96), "Now Playing", LAND_MS);
    still(
        &mut f,
        render_now_playing(real, 162),
        "Now Playing",
        STEP_MS * 2,
    );

    // Settings, then back home to loop.
    still(&mut f, render_settings(), "Settings", LAND_MS);
    still(&mut f, render_home(real, 0), "Home", LAND_MS);

    f
}

fn main() {
    let out = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .map_or_else(
            || PathBuf::from("dap/target/recording/soul-ui-recording.html"),
            PathBuf::from,
        );
    if let Some(parent) = out.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let real = RealLibrary::load(Path::new("E:/audio-library"));
    let fixture = FixtureLibrary;
    let lib: &dyn Library = match &real {
        Some(r) => {
            println!("recording: real library from E:/audio-library");
            r
        }
        None => {
            println!("recording: E:/audio-library not found; using fixture placeholders");
            &fixture
        }
    };

    let frames = build_session(lib, real.as_ref());
    println!("recording: rendered {} frames", frames.len());

    // Build the frames array as a JS literal (base64 data URIs + plain captions — no
    // quotes/backslashes to escape).
    let mut arr = String::from("[");
    for fr in &frames {
        arr.push_str("{s:\"data:image/png;base64,");
        arr.push_str(&base64(&fr.png));
        arr.push_str("\",c:\"");
        arr.push_str(&fr.cap);
        arr.push_str("\",h:");
        arr.push_str(&fr.hold.to_string());
        arr.push_str("},");
    }
    arr.push(']');

    let html = PLAYER.replace("/*__FRAMES__*/", &arr);
    std::fs::write(&out, html).expect("write recording html");
    println!("recording: wrote {}", out.display());

    // Also dump the raw PNG frames + an ffmpeg concat list (per-frame hold
    // durations) so an mp4/gif can be encoded from the exact same frames.
    let frames_dir = out.with_file_name("frames");
    std::fs::create_dir_all(&frames_dir).expect("create frames dir");
    let mut list = String::new();
    for (idx, fr) in frames.iter().enumerate() {
        let name = format!("frame_{idx:04}.png");
        std::fs::write(frames_dir.join(&name), &fr.png).expect("write frame png");
        list.push_str(&format!(
            "file '{name}'\nduration {:.3}\n",
            f64::from(fr.hold) / 1000.0
        ));
    }
    // Repeat the final frame so the concat demuxer holds it for its full duration.
    if let Some(last) = frames.len().checked_sub(1) {
        list.push_str(&format!("file 'frame_{last:04}.png'\n"));
    }
    std::fs::write(frames_dir.join("frames.txt"), &list).expect("write concat list");
    println!(
        "recording: wrote {} PNG frames + frames.txt to {}",
        frames.len(),
        frames_dir.display()
    );
    println!(
        "mp4: (cd {} && ffmpeg -y -f concat -safe 0 -i frames.txt -r 30 \
         -vf scale=560:960:flags=neighbor -pix_fmt yuv420p -c:v libx264 -crf 18 \
         -movflags +faststart ../soul-ui-recording.mp4)",
        frames_dir.display()
    );
    println!(
        "open locally:  file://{}",
        out.canonicalize().unwrap_or(out.clone()).display()
    );
    println!(
        "or serve:      (cd {} && python -m http.server)",
        out.parent().map_or(".", |p| p.to_str().unwrap_or("."))
    );
}

/// The self-contained player page (body content; the browser needs only this file).
/// `/*__FRAMES__*/` is replaced with the frames array literal.
const PLAYER: &str = r##"<title>Soul Audio DAP — screen recording</title>
<style>
  :root{
    --bg:#0e0f12; --bg2:#15171c; --fg:#e9eaee; --muted:#8c909a; --line:#24262c;
    --accent:#2bd4bf; --rec:#ff5a5f; --bezel:#0a0b0d; --bezel-edge:#303338;
  }
  @media (prefers-color-scheme:light){
    :root{ --bg:#eceef1; --bg2:#f6f7f9; --fg:#1a1c20; --muted:#656a73; --line:#d8dbe0;
      --accent:#0c8577; --rec:#d83a3f; --bezel:#1b1d21; --bezel-edge:#34373d; }
  }
  *{box-sizing:border-box}
  body{margin:0;min-height:100vh;background:radial-gradient(1200px 600px at 50% -10%,var(--bg2),var(--bg));
    color:var(--fg);font:15px/1.5 "Helvetica Neue",Helvetica,"Segoe UI",system-ui,sans-serif;
    display:flex;flex-direction:column;align-items:center;padding:28px 20px 40px}
  .top{display:flex;align-items:center;gap:12px;margin-bottom:18px}
  .top h1{font-size:15px;font-weight:600;letter-spacing:.01em;margin:0}
  .rec{display:inline-flex;align-items:center;gap:7px;font:600 12px ui-monospace,Menlo,Consolas,monospace;
    color:var(--muted);letter-spacing:.08em}
  .rec .dot{width:9px;height:9px;border-radius:50%;background:var(--rec);box-shadow:0 0 0 0 var(--rec);
    animation:pulse 1.6s infinite}
  @keyframes pulse{0%{box-shadow:0 0 0 0 color-mix(in srgb,var(--rec) 55%,transparent)}
    70%{box-shadow:0 0 0 7px transparent}100%{box-shadow:0 0 0 0 transparent}}
  @media (prefers-reduced-motion:reduce){.rec .dot{animation:none}}

  .device{background:linear-gradient(180deg,var(--bezel-edge),var(--bezel));
    padding:16px;border-radius:26px;box-shadow:0 1px 0 rgba(255,255,255,.06) inset,
    0 30px 70px rgba(0,0,0,.5),0 2px 8px rgba(0,0,0,.4);border:1px solid var(--bezel-edge)}
  .screen{width:280px;height:480px;background:#fff;border-radius:6px;overflow:hidden;
    box-shadow:0 0 0 1px rgba(0,0,0,.5),0 0 22px rgba(0,0,0,.35) inset}
  .screen img{display:block;width:280px;height:480px;image-rendering:pixelated}

  .caption{margin:20px 0 2px;font-size:18px;font-weight:600;letter-spacing:-.01em;min-height:24px;text-align:center}
  .counter{color:var(--muted);font:12px ui-monospace,Menlo,Consolas,monospace;margin-bottom:16px}

  .bar{--w:0%;width:min(320px,86vw);height:6px;border-radius:99px;background:var(--line);position:relative;cursor:pointer}
  .bar>i{position:absolute;inset:0 auto 0 0;width:var(--w);background:var(--accent);border-radius:99px}
  .bar>b{position:absolute;top:50%;left:var(--w);width:13px;height:13px;border-radius:50%;background:var(--accent);
    transform:translate(-50%,-50%);box-shadow:0 1px 4px rgba(0,0,0,.4)}
  .controls{display:flex;align-items:center;gap:14px;margin-top:16px}
  button{font:inherit;color:var(--fg);background:var(--bg2);border:1px solid var(--line);border-radius:99px;
    padding:8px 14px;cursor:pointer;line-height:1}
  button:hover{border-color:var(--accent)}
  button:focus-visible{outline:2px solid var(--accent);outline-offset:2px}
  .play{width:44px;height:44px;border-radius:50%;font-size:16px;display:grid;place-items:center;padding:0}
  .chip{font:600 12px ui-monospace,Menlo,Consolas,monospace;letter-spacing:.04em}
  footer{margin-top:26px;color:var(--muted);font-size:12.5px;text-align:center;max-width:52ch}
  code{font-family:ui-monospace,Menlo,Consolas,monospace;font-size:.92em}
</style>

<div class="top">
  <span class="rec"><span class="dot"></span>REC</span>
  <h1>Soul Audio DAP · library navigation</h1>
</div>

<div class="device"><div class="screen"><img id="f" alt="DAP screen"></div></div>

<div class="caption" id="cap"></div>
<div class="counter" id="ctr"></div>

<div class="bar" id="bar"><i id="fill"></i><b id="head"></b></div>
<div class="controls">
  <button id="back" title="Previous">⏮</button>
  <button class="play" id="play" title="Play / pause (space)">⏸</button>
  <button id="fwd" title="Next">⏭</button>
  <button class="chip" id="spd" title="Speed">1×</button>
</div>

<footer>Rendered from the firmware's own <code>dap_core::screens</code> at the real 280×480 panel size — the same code that runs on the device. Scroll steps are paced to the e-ink partial-refresh cadence. No hardware, no network.</footer>

<script>
  const FRAMES = /*__FRAMES__*/;
  const img = document.getElementById('f'), cap = document.getElementById('cap'),
        ctr = document.getElementById('ctr'), fill = document.getElementById('fill'),
        head = document.getElementById('head'), bar = document.getElementById('bar'),
        play = document.getElementById('play'), spd = document.getElementById('spd');
  const SPEEDS = [1, 2, 0.5]; let si = 0;
  let i = 0, playing = true, timer = null;

  function render(){
    const fr = FRAMES[i];
    img.src = fr.s; cap.textContent = fr.c;
    ctr.textContent = `frame ${String(i+1).padStart(2,'0')} / ${FRAMES.length}`;
    const pct = FRAMES.length <= 1 ? 0 : (i/(FRAMES.length-1))*100;
    fill.style.width = pct + '%'; head.style.setProperty('--w', pct + '%');
    bar.style.setProperty('--w', pct + '%');
  }
  function schedule(){
    clearTimeout(timer);
    if(!playing) return;
    timer = setTimeout(()=>{ i = (i+1) % FRAMES.length; render(); schedule(); },
                       FRAMES[i].h / SPEEDS[si]);
  }
  function setPlaying(p){ playing = p; play.textContent = p ? '⏸' : '▶';
    if(p) schedule(); else clearTimeout(timer); }
  function go(idx){ i = (idx + FRAMES.length) % FRAMES.length; render(); schedule(); }

  play.onclick = ()=> setPlaying(!playing);
  document.getElementById('fwd').onclick = ()=>{ setPlaying(false); go(i+1); };
  document.getElementById('back').onclick = ()=>{ setPlaying(false); go(i-1); };
  spd.onclick = ()=>{ si = (si+1)%SPEEDS.length; spd.textContent = SPEEDS[si] + '×'; schedule(); };
  bar.onclick = (e)=>{ const r = bar.getBoundingClientRect();
    const f = Math.max(0, Math.min(1, (e.clientX - r.left)/r.width));
    setPlaying(false); go(Math.round(f*(FRAMES.length-1))); };
  addEventListener('keydown', (e)=>{ if(e.code==='Space'){ e.preventDefault(); setPlaying(!playing); }
    else if(e.code==='ArrowRight'){ setPlaying(false); go(i+1); }
    else if(e.code==='ArrowLeft'){ setPlaying(false); go(i-1); } });

  render(); setPlaying(true);
</script>"##;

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
