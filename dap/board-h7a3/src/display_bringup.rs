//! Dev-only e-paper panel bring-up (feature `display-bringup`). Drives the
//! Waveshare 3.7" (SSD1677) HAT on SPI1/CN7 directly from the async `main`: init →
//! draw the shared test pattern → one full refresh → deep-sleep. Validates the
//! wiring + the `epd-ssd167x` byte sequence on silicon; it does NOT touch the `App`
//! display port.
//!
//! The pattern comes from `eink_content::draw_bringup_pattern`, the same function
//! the host preview (`cargo xtask preview`) renders — so what the panel shows and
//! what the PC preview shows are one source of truth.
//!
//! SAFETY: `sleep()` is reached on every path — an energised panel left un-slept
//! after a refresh is permanently damaged (docs/hardware/DISPLAY-SSD1677-3IN7.md §5).

use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::Peri;
use embassy_time::Delay;
use embedded_hal_bus::spi::ExclusiveDevice;

use epd_ssd167x::{DisplayDriver, Ssd167x, Waveshare37};

use dap_core::obs;
use dap_hw_spec::devboard;

/// One-shot panel bring-up. `spi1`/`sck`/`mosi` are the SPI1 peripheral + PA5/PA7;
/// `cs`/`dc`/`rst`/`busy` are PD14/PD15/PA6/PB9.
///
/// SPI is **blocking** (`new_blocking_txonly`), wrapped in embassy's `BlockingAsync`
/// to present the async `SpiBus` the `epd-ssd167x` driver requires. The async DMA
/// constructor needs `bind_interrupts!`, which expands to `unsafe` — disallowed by
/// this crate's `#![forbid(unsafe_code)]` (ADR 0003). A blocking bus is fine: the
/// panel is write-only and refresh (seconds) dwarfs the KB-scale transfer.
#[allow(clippy::too_many_arguments)]
pub async fn run(
    spi1: Peri<'static, embassy_stm32::peripherals::SPI1>,
    sck: Peri<'static, embassy_stm32::peripherals::PA5>,
    mosi: Peri<'static, embassy_stm32::peripherals::PA7>,
    cs: Peri<'static, embassy_stm32::peripherals::PD14>,
    dc: Peri<'static, embassy_stm32::peripherals::PD15>,
    rst: Peri<'static, embassy_stm32::peripherals::PA6>,
    busy: Peri<'static, embassy_stm32::peripherals::PB9>,
) {
    for dpin in devboard::DISPLAY_SPI1 {
        obs::info!(
            "display: pin {=str} = {=str} ({=str})",
            dpin.signal,
            dpin.pin,
            dpin.header
        );
    }

    let mut cfg = SpiConfig::default();
    cfg.frequency = Hertz(devboard::DISPLAY_SPI_HZ);
    // Write-only (no MISO): SCK=PA5, MOSI=PA7. Mode 0 / MSB-first = embassy default.
    let bus = Spi::new_blocking_txonly(spi1, sck, mosi, cfg);
    let bus = BlockingAsync::new(bus); // blocking SpiBus -> async SpiBus for the driver
    let cs = Output::new(cs, Level::High, Speed::VeryHigh);
    // `ExclusiveDevice::new` only fails setting CS; an embassy `Output` is Infallible.
    let dev = match ExclusiveDevice::new(bus, cs, Delay) {
        Ok(d) => d,
        Err(e) => match e {},
    };

    let dc = Output::new(dc, Level::Low, Speed::VeryHigh);
    let rst = Output::new(rst, Level::High, Speed::VeryHigh);
    let busy = Input::new(busy, Pull::None);

    let mut epd = Ssd167x::<Waveshare37, _, _, _, _, _>::new(dev, dc, rst, busy, Delay);
    obs::info!(
        "display: SPI1 @ {=u32} Hz, Waveshare37 280x480 — init",
        devboard::DISPLAY_SPI_HZ
    );

    if let Err(e) = epd.init().await {
        obs::error!("display: init failed: {}", e);
        let _ = epd.sleep().await; // nothing is energised, but keep the panel parked
        return;
    }
    obs::info!("display: init ok");

    if let Err(e) = eink_content::draw_bringup_pattern(&mut epd) {
        obs::error!("display: draw failed: {}", e);
    }

    let refreshed = epd.refresh_full().await;
    match &refreshed {
        Ok(()) => obs::info!("display: full refresh ok (~3s) — pattern should be visible"),
        Err(e) => obs::error!("display: full refresh failed: {}", e),
    }

    // SAFETY-CRITICAL: always deep-sleep, regardless of the refresh outcome.
    match epd.sleep().await {
        Ok(()) => obs::info!("display: deep sleep (0x10<-0x03) — panel parked"),
        Err(e) => obs::error!("display: sleep failed: {}", e),
    }

    obs::info!("display: --- hardware-validate checklist (observe the panel) ---");
    obs::info!("display:  1 full-width border all 4 edges drawn (X-window fill)?");
    obs::info!("display:  2 top-LEFT square + arrow UP + TOP/SOUL readable (orientation)?");
    obs::info!("display:  4 border crisp (0x3C<-0x01 LUT1)?");
    obs::info!("display:  5 contrast/ghosting ok (booster 5th byte 0x80)?");
    obs::info!(
        "display:  7 refresh={=bool} sleep entered — stable, low-power?",
        refreshed.is_ok()
    );
}
