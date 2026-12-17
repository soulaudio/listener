//! On-hardware e-ink benchmark runner (feature `eink-bench`). Reuses the
//! `display_bringup` SPI1/GPIO + `Ssd167x::<Waveshare37>` construction, then times each
//! refresh mode and emits plain `key=value` RTT lines for the host `cargo xtask bench`.
//! The firmware only times + emits raw samples; the host computes all statistics.

use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::Peri;
use embassy_time::{Delay, Duration, Instant, Timer};
use embedded_graphics::prelude::{Point, Size};
use embedded_graphics::primitives::Rectangle;
use embedded_hal_bus::spi::ExclusiveDevice;

use epd_ssd167x::{DisplayDriver, Ssd167x, Waveshare37};

use dap_core::obs;
use dap_hw_spec::devboard;

/// Samples per mode. Full waveforms are slow + consistent (fewer); fast modes get more.
/// Sized so the whole run fits the host's ~120 s capture window.
const N_FULL: u32 = 6;
const N_FAST: u32 = 20;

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

    obs::info!(
        "BENCH_META panel=Waveshare37 w=280 h=480 spi_hz={=u32} profile=release",
        devboard::DISPLAY_SPI_HZ
    );

    // Self-test: a known 1000 ms wait must read back ~1000 ms (proves the timebase).
    let t = Instant::now();
    Timer::after(Duration::from_millis(1000)).await;
    obs::info!(
        "BENCH_SELFTEST check=clock measured_ms={=u64} expected_ms=1000",
        t.elapsed().as_millis()
    );

    if epd.init().await.is_err() {
        obs::error!("BENCH_ERROR stage=init — panel not responding (see the display doctor)");
        let _ = epd.sleep().await;
        return;
    }
    // One-shot BUSY-line diagnostic: does BUSY ever assert HIGH during a full refresh,
    // and for how long? (`idle_high` = level before activation.) Classifies a flaky /
    // dead / mis-polarity BUSY independently of the timing loops below.
    eink_content::draw_bringup_pattern(&mut epd).ok();
    match epd.probe_full_refresh().await {
        Ok((idle_high, ever_high, high_ms)) => obs::info!(
            "BENCH_BUSYPROBE idle_high={=bool} ever_high={=bool} high_ms={=u32}",
            idle_high,
            ever_high,
            high_ms
        ),
        Err(_) => obs::error!("BENCH_BUSYPROBE stage=probe failed"),
    }

    // Warm-up refresh (discarded): the first refresh after init is not representative.
    eink_content::draw_bringup_pattern(&mut epd).ok();
    let _ = epd.refresh_full().await;

    // --- full (GC / 4-gray) ---
    let mut busy_ok = true;
    for i in 0..N_FULL {
        eink_content::draw_bringup_pattern(&mut epd).ok();
        let t = Instant::now();
        let r = epd.refresh_full().await;
        let ms = t.elapsed().as_millis();
        let busy_ms = epd.last_busy_ms();
        if r.is_err() || busy_ms < 50 {
            busy_ok = false;
        }
        obs::info!(
            "BENCH_SAMPLE mode=full run={=u32} ms={=u64} busy_ms={=u32}",
            i,
            ms,
            busy_ms
        );
    }
    obs::info!("BENCH_MODE mode=full busy_asserted={=bool}", busy_ok);

    // --- fast (DU) ---
    busy_ok = true;
    for i in 0..N_FAST {
        eink_content::draw_bringup_pattern(&mut epd).ok();
        let t = Instant::now();
        let r = epd.refresh_fast().await;
        let ms = t.elapsed().as_millis();
        let busy_ms = epd.last_busy_ms();
        if r.is_err() || busy_ms < 50 {
            busy_ok = false;
        }
        obs::info!(
            "BENCH_SAMPLE mode=fast run={=u32} ms={=u64} busy_ms={=u32}",
            i,
            ms,
            busy_ms
        );
    }
    obs::info!("BENCH_MODE mode=fast busy_asserted={=bool}", busy_ok);

    // --- partial (full-screen window) ---
    busy_ok = true;
    for i in 0..N_FAST {
        eink_content::draw_bringup_pattern(&mut epd).ok();
        let t = Instant::now();
        let r = epd.refresh_partial().await;
        let ms = t.elapsed().as_millis();
        let busy_ms = epd.last_busy_ms();
        if r.is_err() || busy_ms < 50 {
            busy_ok = false;
        }
        obs::info!(
            "BENCH_SAMPLE mode=partial_full run={=u32} ms={=u64} busy_ms={=u32}",
            i,
            ms,
            busy_ms
        );
    }
    obs::info!(
        "BENCH_MODE mode=partial_full busy_asserted={=bool}",
        busy_ok
    );

    // --- a2_tiny: windowed A2 (the interactive now-playing tick) ---
    // A small 64x32 window (8-px-X-aligned) isolates the A2 waveform time from the
    // full-frame upload — the real cost of a 1 Hz progress/time tick.
    let tiny = Rectangle::new(Point::new(104, 224), Size::new(64, 32));
    busy_ok = true;
    for i in 0..N_FAST {
        eink_content::draw_bringup_pattern(&mut epd).ok();
        let t = Instant::now();
        let r = epd.refresh_partial_area(tiny).await;
        let ms = t.elapsed().as_millis();
        let busy_ms = epd.last_busy_ms();
        if r.is_err() || busy_ms == 0 {
            busy_ok = false;
        }
        obs::info!(
            "BENCH_SAMPLE mode=a2_tiny run={=u32} ms={=u64} busy_ms={=u32}",
            i,
            ms,
            busy_ms
        );
    }
    obs::info!("BENCH_MODE mode=a2_tiny busy_asserted={=bool}", busy_ok);

    let _ = epd.sleep().await;
    obs::info!("BENCH_DONE");
}
