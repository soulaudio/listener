//! Soul Audio Listener bootloader — embassy-boot dual-bank A/B (issue #103).
//!
//! Flashed at the very start of flash (BOOTLOADER partition, 0x08000000). On
//! every reset it runs first, applies any pending firmware swap (copy-based,
//! power-fail-safe), then jumps to the application at ACTIVE (0x08040000). If the
//! previously-swapped image did not confirm itself healthy (via `mark_booted()`),
//! embassy-boot rolls back to the prior image on the next reset — the anti-brick
//! guarantee.
//!
//! When the running application has marked the STATE partition for DFU (the user
//! requested a firmware update; the app's `embassy-usb-dfu` runtime interface did
//! `mark_dfu()` + reset), `BootLoader::prepare` reports `State::DfuDetach` and we
//! enumerate as a USB DFU device instead of booting: the host (`dfu-nusb`) downloads
//! the new image into the DFU partition, we `mark_updated()`, and on the next reset
//! the swap applies. The USB device runs via `block_on` — no async executor.
//!
//! UNSAFE POLICY: unlike every other crate in the workspace, this binary is NOT
//! `#![forbid(unsafe_code)]`. The jump into the application (`bl.load`) is an
//! inherently unsafe operation — it fetches the app's raw vector table, sets the
//! stack pointer, and branches — with no safe wrapper in embassy-boot. The
//! `unsafe` is confined to this bootloader, isolated exactly like cortex-m-rt's
//! reset-time RAM scrub. See docs/adr/0020.

#![no_std]
#![no_main]

use core::cell::RefCell;

use cortex_m_rt::{entry, exception};
#[cfg(feature = "defmt")]
use defmt_rtt as _;
use embassy_boot_stm32::{
    AlignedBuffer, BlockingFirmwareUpdater, BootLoader, BootLoaderConfig, FirmwareUpdaterConfig,
    State,
};
use embassy_stm32::flash::{Flash, BANK1_REGION, WRITE_SIZE};
use embassy_stm32::{bind_interrupts, peripherals, usb};
use embassy_sync::blocking_mutex::Mutex;
use embassy_usb::msos::{self, windows_version};
use embassy_usb::Builder;
use embassy_usb_dfu::consts::DfuAttributes;
use embassy_usb_dfu::{new_state, usb_dfu, ResetImmediate};

bind_interrupts!(struct Irqs {
    OTG_HS => usb::InterruptHandler<peripherals::USB_OTG_HS>;
});

// Same VID/PID as the application (dap_core::identity) so the host sees the one
// device switch into DFU mode; the DFU interface class distinguishes the mode.
// Hardcoded (not via dap-core) to keep the bootloader small.
const VID: u16 = 0x1209;
const PID: u16 = 0x0001;
// WinUSB DeviceInterfaceGUID so the host's pure-Rust DFU driver (dfu-nusb) can
// claim the DFU interface on Windows. Distinct from the app's vendor-interface
// GUID (a different interface, a different mode).
const DFU_INTERFACE_GUIDS: &[&str] = &["{C0DEFA17-0DF0-4B00-A1D0-900D900D900D}"];

#[entry]
fn main() -> ! {
    // The bootloader runs FIRST on every power-on, and PWR_CR3 is write-once per
    // power-on, so IT must set the correct supply config — DirectSMPS for this
    // board (ADR 0016; LDO collapses VCORE and bricks the core). hsi48 + usbsel
    // give USB its 48 MHz kernel clock for the DFU path (harmless when not used).
    let mut config = embassy_stm32::Config::default();
    config.rcc.supply_config = embassy_stm32::rcc::SupplyConfig::DirectSMPS;
    config.rcc.hsi48 = Some(embassy_stm32::rcc::Hsi48Config::new());
    config.rcc.mux.usbsel = embassy_stm32::rcc::mux::Usbsel::HSI48;
    let p = embassy_stm32::init(config);

    // Split the 2 MB dual-bank flash: ACTIVE + STATE in bank 1, the staged DFU
    // image in bank 2.
    let layout = Flash::new_blocking(p.FLASH).into_blocking_regions();
    let flash_bank1 = Mutex::new(RefCell::new(layout.bank1_region));
    let flash_bank2 = Mutex::new(RefCell::new(layout.bank2_region));

    // (active, dfu, state): active + state in bank 1, dfu in bank 2.
    let config =
        BootLoaderConfig::from_linkerfile_blocking(&flash_bank1, &flash_bank2, &flash_bank1);
    let active_offset = config.active.offset();
    let bl = BootLoader::prepare::<_, _, _, 2048>(config);

    // The application requested a firmware update (marked STATE for DFU): receive
    // the new image over USB DFU, then reset. prepare() borrowed the partitions by
    // value and returned them; re-borrow bank 1/2 for the updater here.
    if bl.state == State::DfuDetach {
        let mut driver_cfg = usb::Config::default();
        // The NUCLEO-H7A3ZI-Q has no reliable VBUS sense wired (SB21), matching the
        // application's driver config.
        driver_cfg.vbus_detection = false;
        let mut ep_out_buffer = [0u8; 256];
        let driver = usb::Driver::new_fs(
            p.USB_OTG_HS,
            Irqs,
            p.PA12,
            p.PA11,
            &mut ep_out_buffer,
            driver_cfg,
        );

        let mut cfg = embassy_usb::Config::new(VID, PID);
        cfg.manufacturer = Some("Soul Audio");
        cfg.product = Some("Soul Audio Listener (DFU)");
        cfg.max_packet_size_0 = 64;
        cfg.self_powered = false;

        // dfu = bank 2, state = bank 1 (the memory.x __bootloader_* symbols).
        let fw_config = FirmwareUpdaterConfig::from_linkerfile_blocking(&flash_bank2, &flash_bank1);
        let mut magic = AlignedBuffer([0u8; WRITE_SIZE]);
        let updater = BlockingFirmwareUpdater::new(fw_config, &mut magic.0[..]);

        let mut config_descriptor = [0u8; 256];
        let mut bos_descriptor = [0u8; 256];
        // MS OS 2.0 descriptor buffer. MUST be non-empty: the WinUSB auto-binding
        // below (`msos_descriptor` + the device- and function-level `msos_feature`s)
        // writes the compatible-id + DeviceInterfaceGUID property into THIS buffer.
        // Passing `&mut []` made embassy-usb panic ("MS OS descriptor buffer full")
        // the instant the first feature was added — the panic handler's `udf` then
        // raised an UNDEFINSTR HardFault, the HardFault handler reset, and the
        // bootloader reset-looped in DFU mode without ever enumerating. 512 matches
        // the application side (board-h7a3's USB_MSOS_DESC).
        let mut msos_descriptor = [0u8; 512];
        let mut control_buf = [0u8; 4096];
        // WILL_DETACH is what makes the update finish over USB on Windows. embassy-usb
        // 0.6's DFU handler only calls `system_reset()` on a USB *bus reset* (which the
        // host's WinUSB backend cannot issue) UNLESS WILL_DETACH is set, in which case
        // it self-resets on the host's manifest-phase DFU_GETSTATUS instead
        // (`embassy_usb::class::dfu::dfu_mode`, the ManifestSync arm). It also tells the
        // host side (dfu-core) not to attempt that impossible bus reset at all. Without
        // it the image downloads and STATE is armed, but the device never reboots to
        // apply the swap on Windows.
        let mut state = new_state(
            updater,
            DfuAttributes::CAN_DOWNLOAD | DfuAttributes::WILL_DETACH,
            ResetImmediate,
        );

        let mut builder = Builder::new(
            driver,
            cfg,
            &mut config_descriptor,
            &mut bos_descriptor,
            &mut msos_descriptor,
            &mut control_buf,
        );

        // WinUSB auto-binding so the host's pure-Rust DFU driver can claim the
        // interface without a manual Zadig step. On a single-interface device the
        // device-level headers suffice, but add them at the function level too (the
        // app side is composite, so mirror the pattern).
        builder.msos_descriptor(windows_version::WIN8_1, 2);
        builder.msos_feature(msos::CompatibleIdFeatureDescriptor::new("WINUSB", ""));
        builder.msos_feature(msos::RegistryPropertyFeatureDescriptor::new(
            "DeviceInterfaceGUIDs",
            msos::PropertyData::RegMultiSz(DFU_INTERFACE_GUIDS),
        ));

        usb_dfu::<_, _, _, _, 4096>(&mut builder, &mut state, |func| {
            func.msos_feature(msos::CompatibleIdFeatureDescriptor::new("WINUSB", ""));
            func.msos_feature(msos::RegistryPropertyFeatureDescriptor::new(
                "DeviceInterfaceGUIDs",
                msos::PropertyData::RegMultiSz(DFU_INTERFACE_GUIDS),
            ));
        });

        let mut dev = builder.build();
        // Runs the DFU device until the host finishes the download and resets us
        // (ResetImmediate on manifest). On that reset we re-enter main; prepare()
        // then applies the swap and we fall through to load the new image.
        embassy_futures::block_on(dev.run());
    }

    // SAFETY: jump into the application reset vector at ACTIVE. The only unsafe in
    // the workspace; see the crate-level UNSAFE POLICY note above.
    unsafe { bl.load(BANK1_REGION.base() + active_offset) }
}

#[no_mangle]
#[cfg_attr(target_os = "none", link_section = ".HardFault.user")]
unsafe extern "C" fn HardFault() {
    cortex_m::peripheral::SCB::sys_reset();
}

#[exception]
unsafe fn DefaultHandler(_: i16) -> ! {
    const SCB_ICSR: *const u32 = 0xE000_ED04 as *const u32;
    let irqn = unsafe { core::ptr::read_volatile(SCB_ICSR) } as u8 as i16 - 16;
    panic!("DefaultHandler #{:?}", irqn);
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    cortex_m::asm::udf();
}
