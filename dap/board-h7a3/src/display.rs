//! Real e-ink display pipeline: drives the SSD1677 panel with the app's UI.
//!
//! [`BoardDisplay`] is the App's sync `Gray4` [`Display`](dap_core::display::Display)
//! port. It draws thresholded pixels into a shared 1bpp framebuffer ([`SHARED_FB`]);
//! its `EinkRefresh` methods are no-ops because the main loop drives the real,
//! *async* refresh itself — it already receives the App's `RefreshAction` from
//! `firmware::step`, and calls [`present`] to blit the shared frame into the async
//! driver and run the waveform.
//!
//! **Single-task (inline) refresh, deliberately:** audio/power/controls are still
//! stub ports, so there is no real-time work to protect from the ~0.5–1 s refresh
//! await. The main loop owns both the `App` and the driver and refreshes between
//! `firmware::step` calls — no cross-task sharing to synchronize. When real audio
//! DMA lands, move the driver into a decoupled task fed by a `Signal` (issue #108);
//! `SHARED_FB` + `present` are already the seam for that.

use core::cell::RefCell;

use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::mode::Blocking;
use embassy_stm32::peripherals;
use embassy_stm32::spi::mode::Master;
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::Peri;
use embassy_sync::blocking_mutex::{raw::ThreadModeRawMutex, Mutex};
use embassy_time::Delay;
use embedded_graphics::pixelcolor::{BinaryColor, Gray4, GrayColor};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_hal_bus::spi::ExclusiveDevice;

use dap_core::display::refresh::RefreshAction;
use dap_core::display::{DisplayError, EinkRefresh};
use dap_core::obs::{Health, HealthCheck};
use dap_hw_spec::devboard;
use epd_ssd167x::{DisplayDriver, Ssd167x, Waveshare37};

/// Waveshare37 geometry (the dev panel). `now_playing` reflows to this via the
/// `OriginDimensions` [`BoardDisplay`] reports.
const W: u32 = 280;
const H: u32 = 480;
const STRIDE: usize = (W as usize).div_ceil(8); // 35 bytes/row
const FB_LEN: usize = STRIDE * H as usize; // 16 800 bytes

/// Gray4 luma below this → black (`On`). Midpoint, matching `epd_ssd167x::Gray4Adapter`.
const THRESHOLD: u8 = 8;

/// Whole-screen rotation for the committed frame. The dev panel is mounted
/// upside-down, so [`present`] rotates every frame 180° on its way to the
/// controller. **This is the single knob for screen orientation** — set `false`
/// if the panel is remounted upright. It covers every screen (loading, health,
/// and the app) because they all commit through [`present`], and it leaves
/// `SHARED_FB` + the dirty-tracking in logical coordinates (only the output to the
/// controller is rotated).
const DISPLAY_ROTATE_180: bool = true;

/// The logical 1bpp frame the App draws (bit set = black). Shared between
/// [`BoardDisplay::draw_iter`] (called inside `firmware::step`) and [`present`]
/// (called just after, in the same main task) — sequential, never concurrent and
/// never held across an `.await`, so a thread-mode mutex is sufficient and keeps the
/// board `#![forbid(unsafe_code)]` (no `static mut`).
static SHARED_FB: Mutex<ThreadModeRawMutex, RefCell<[u8; FB_LEN]>> =
    Mutex::new(RefCell::new([0; FB_LEN]));

/// Byte footprint of [`SHARED_FB`] as an AXI-SRAM static — the exact `size_of`
/// of the static's type (the framebuffer plus the `RefCell` borrow flag and the
/// zero-size `ThreadModeRawMutex`), exposed so `main.rs`'s compile-time
/// memory-budget assert can count it. That assert was blind to the display
/// framebuffers the #108 pipeline added; counting this closes most of the gap.
/// The embassy task POOL (the `#[embassy_executor::main]` future's static
/// arena) is NOT compile-time countable from Rust — `cargo xtask memory` reads
/// the real `.bss` for the authoritative whole-statics figure.
pub(crate) const SHARED_FB_BYTES: usize =
    core::mem::size_of::<Mutex<ThreadModeRawMutex, RefCell<[u8; FB_LEN]>>>();

/// The App's `Display` port for the real panel. Zero-size (draws into [`SHARED_FB`]),
/// declaring the panel's 280×480 so the UI reflows to the dev panel.
#[derive(Debug, Default)]
pub struct BoardDisplay;

impl DrawTarget for BoardDisplay {
    type Color = Gray4;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        SHARED_FB.lock(|cell: &RefCell<[u8; FB_LEN]>| {
            let mut fb = cell.borrow_mut();
            for Pixel(p, color) in pixels {
                if p.x < 0 || p.y < 0 {
                    continue;
                }
                let (x, y) = (p.x as u32, p.y as u32);
                if x >= W || y >= H {
                    continue;
                }
                let idx = y as usize * STRIDE + (x as usize / 8);
                let mask = 0x80u8 >> (x % 8);
                if color.luma() < THRESHOLD {
                    fb[idx] |= mask; // black
                } else {
                    fb[idx] &= !mask; // white
                }
            }
        });
        Ok(())
    }
}

impl OriginDimensions for BoardDisplay {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl EinkRefresh for BoardDisplay {
    // No-ops: the main loop runs the real async refresh from the App's RefreshAction
    // (see module docs + [`present`]).
    fn full_refresh(&mut self) -> Result<(), DisplayError> {
        Ok(())
    }
    fn partial_refresh(&mut self, _area: Rectangle) -> Result<(), DisplayError> {
        Ok(())
    }
}

impl HealthCheck for BoardDisplay {
    const COMPONENT: &'static str = "display";
    // The panel's real health is established at `build()` (init succeeds/fails, logged);
    // this zero-size port holds no driver to probe, so it reports Ok.
    fn check(&mut self) -> Health {
        Health::Ok
    }
    fn last(&self) -> Health {
        Health::Ok
    }
}

// The concrete driver type for this board's SPI1/CN7 wiring (write-only, blocking SPI
// wrapped for the driver's async SpiDevice bound via `BlockingAsync`).
type EpdBus = BlockingAsync<Spi<'static, Blocking, Master>>;
type EpdDev = ExclusiveDevice<EpdBus, Output<'static>, Delay>;
/// The board's initialised SSD1677 driver over the Waveshare37 panel.
pub type BoardEpd =
    Ssd167x<Waveshare37, EpdDev, Output<'static>, Output<'static>, Input<'static>, Delay>;

/// Build + initialise the panel driver from this board's SPI1/CN7 pins. Returns `None`
/// (after the driver's own init error) if the panel doesn't respond, so a missing panel
/// can't HardFault the boot — the board just runs without a display.
#[allow(clippy::too_many_arguments)]
pub async fn build(
    spi1: Peri<'static, peripherals::SPI1>,
    sck: Peri<'static, peripherals::PA5>,
    mosi: Peri<'static, peripherals::PA7>,
    cs: Peri<'static, peripherals::PD14>,
    dc: Peri<'static, peripherals::PD15>,
    rst: Peri<'static, peripherals::PA6>,
    busy: Peri<'static, peripherals::PB9>,
) -> Option<BoardEpd> {
    let mut cfg = SpiConfig::default();
    cfg.frequency = Hertz(devboard::DISPLAY_SPI_HZ);
    let bus = BlockingAsync::new(Spi::new_blocking_txonly(spi1, sck, mosi, cfg));
    let cs = Output::new(cs, Level::High, Speed::VeryHigh);
    let dev = match ExclusiveDevice::new(bus, cs, Delay) {
        Ok(d) => d,
        Err(e) => match e {},
    };
    let dc = Output::new(dc, Level::Low, Speed::VeryHigh);
    let rst = Output::new(rst, Level::High, Speed::VeryHigh);
    let busy = Input::new(busy, Pull::Up);
    let mut epd = Ssd167x::<Waveshare37, _, _, _, _, _>::new(dev, dc, rst, busy, Delay);
    if epd.init().await.is_err() {
        return None;
    }
    Some(epd)
}

/// Blit the shared frame into the driver (via the driver's own `DrawTarget`, so the
/// panel mirror + 1bpp packing stay single-sourced in the driver), then run the
/// refresh waveform for `action`. `RefreshAction::None` is a no-op.
pub async fn present(epd: &mut BoardEpd, action: RefreshAction) {
    // Draw the shared 1bpp frame into the driver as BinaryColor. Done inside the lock,
    // which releases before the async refresh (no await is held across the borrow).
    SHARED_FB.lock(|cell: &RefCell<[u8; FB_LEN]>| {
        let fb = cell.borrow();
        // `&[u8; N]` is Copy, so both closures can capture it by `move` without
        // consuming the single `Ref` borrow.
        let fb_ref: &[u8; FB_LEN] = &fb;
        let pixels = (0..H).flat_map(move |y| {
            (0..W).map(move |x| {
                let on = fb_ref[y as usize * STRIDE + (x as usize / 8)] & (0x80u8 >> (x % 8)) != 0;
                let color = if on {
                    BinaryColor::On
                } else {
                    BinaryColor::Off
                };
                // Rotate the whole frame 180° on output if the panel is upside-down.
                let (ox, oy) = if DISPLAY_ROTATE_180 {
                    (W - 1 - x, H - 1 - y)
                } else {
                    (x, y)
                };
                Pixel(Point::new(ox as i32, oy as i32), color)
            })
        });
        let _ = epd.draw_iter(pixels);
    });
    match action {
        RefreshAction::Full => {
            let _ = epd.refresh_full().await;
        }
        RefreshAction::Partial(area) => {
            // The committed frame is rotated on output, so the partial window must be too.
            let a = if DISPLAY_ROTATE_180 {
                rotate_area_180(area)
            } else {
                area
            };
            let _ = epd.refresh_partial_area(a).await;
        }
        RefreshAction::None => {}
    }
}

/// 180°-rotate a panel-space rectangle — the partial-refresh window for a
/// [`DISPLAY_ROTATE_180`] frame. A rect `[x, x+w) × [y, y+h)` maps to
/// `[W-x-w, W-x) × [H-y-h, H-y)`.
fn rotate_area_180(area: Rectangle) -> Rectangle {
    let w = area.size.width as i32;
    let h = area.size.height as i32;
    Rectangle::new(
        Point::new(
            W as i32 - area.top_left.x - w,
            H as i32 - area.top_left.y - h,
        ),
        area.size,
    )
}
