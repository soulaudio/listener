//! `board-h7a3` — the STM32H7A3 firmware entry point.
//!
//! Now `#![forbid(unsafe_code)]`. The one `unsafe` block this file used to carry
//! (`HEAP.init`, for a 4 KB `embedded_alloc` arena) is gone: that heap existed
//! ONLY to satisfy a link-time `alloc` requirement leaked by the v1 `eink-system`
//! display toolkit. ui-4 moved the DAP onto the no-alloc `eink-ui` toolkit
//! (proven by `dap-sim`'s `alloc_policy` test), so the whole embedded path is
//! alloc-free and this crate needs neither an allocator nor `unsafe`.
//!
//! **Build profile:** `--release` is the measured stack/perf reference (the
//! `STACK_RESERVE_BYTES` budget and `tools/mcu-stackprobe` figures are release
//! numbers). The dev profile would otherwise construct the ~201 KiB `App` on the
//! stack and HardFault at boot, so `dap/Cargo.toml` pins `board-h7a3` + `dap-core`
//! to `opt-level = 3` in dev as well — enough for RVO to build `App` in place in
//! `APP_CELL`, so `cargo run` (debug) boots too, just larger/less-measured than release.
#![no_std]
#![no_main]
#![forbid(unsafe_code)]

use defmt_rtt as _;
use panic_probe as _;

use embassy_executor::Spawner;
use embassy_stm32::gpio::{Input, Level, Output, Pull, Speed};
use embassy_stm32::mode::Blocking;
use embassy_stm32::spi::mode::Master;
use embassy_stm32::spi::{Config as SpiConfig, Spi};
use embassy_stm32::time::Hertz;
use embassy_stm32::timer::qei::{Config as QeiConfig, Qei, QeiMode};
use embassy_stm32::usb;
use embassy_stm32::{bind_interrupts, peripherals, Peri};
use embassy_time::{Delay, Duration, Timer};
use embassy_usb::driver::{Endpoint, EndpointIn, EndpointOut};
use embassy_usb::msos::{self, windows_version};
use embassy_usb::{Builder, UsbDevice};
// Over-USB firmware update, app side (#103, ADR 0020).
use core::cell::RefCell;
use embassy_boot_stm32::{AlignedBuffer, BlockingFirmwareState, FirmwareUpdaterConfig};
use embassy_embedded_hal::flash::partition::BlockingPartition;
use embassy_stm32::flash::{Flash, WRITE_SIZE};
use embassy_sync::blocking_mutex::raw::NoopRawMutex;
use embassy_sync::blocking_mutex::Mutex as BlockingMutex;
use embedded_hal_bus::spi::ExclusiveDevice;
use embedded_sdmmc::{
    Block, BlockDevice, BlockIdx, Mode, SdCard, ShortFileName, TimeSource, Timestamp, VolumeIdx,
    VolumeManager,
};
use msc_scsi::{Action, Cbw, CswStatus, Scsi};
use static_cell::StaticCell;

use dap_core::app::{App, AppConfig};
use dap_core::display::refresh::RefreshAction;
use dap_core::firmware;
use dap_core::obs;
use dap_core::stub::{StubPower, StubSink};
// StubDisplay is only the Display port when a dev harness (display-bringup / eink-bench)
// owns the panel; the normal build uses the real `display::BoardDisplay`.
#[cfg(any(feature = "display-bringup", feature = "eink-bench"))]
use dap_core::stub::StubDisplay;
use dap_hw_spec::devboard;
use storage_fat32::SdStorage;

#[cfg(feature = "bench")]
mod bench;

// ---------------------------------------------------------------------------
// USB device identity (#100): enumerate over CN13 (OTG-FS, PA11=DM / PA12=DP) as
// "Soul Audio Listener" with the identity VID/PID/serial/bcdDevice. The descriptor
// values come from `dap_core::identity` (the host-tested source of truth), so the
// board and the golden tests agree by construction. Spawned BEFORE storage so
// enumeration is independent of the hand-wired (flaky) SD bus. The 48 MHz USB
// kernel clock is HSI48 (set in `main`'s RCC config; the board has no HSE).
// ---------------------------------------------------------------------------
// The H7A3 has a single USB OTG instance named `USB_OTG_HS` in the PAC; on this
// board its PA11/PA12 pads run the embedded **full-speed** PHY (CN13), so it is
// driven via `new_fs` even though the peripheral/IRQ carry the `HS` name.
bind_interrupts!(struct Irqs {
    OTG_HS => usb::InterruptHandler<peripherals::USB_OTG_HS>;
});

type UsbDriver = usb::Driver<'static, peripherals::USB_OTG_HS>;

static USB_EP_OUT: StaticCell<[u8; 256]> = StaticCell::new();
static USB_CONFIG_DESC: StaticCell<[u8; 256]> = StaticCell::new();
static USB_BOS_DESC: StaticCell<[u8; 256]> = StaticCell::new();
// 512, not 256: the MS-OS 2.0 descriptor now carries TWO WinUSB function subsets
// (the vendor interface AND the DFU runtime interface, #103), ~160 B each — more
// than 256. embassy panics "MS OS descriptor buffer full" if this is too small.
static USB_MSOS_DESC: StaticCell<[u8; 512]> = StaticCell::new();
static USB_CONTROL_BUF: StaticCell<[u8; 128]> = StaticCell::new();
static USB_SERIAL: StaticCell<heapless::String<{ dap_core::identity::SERIAL_LEN }>> =
    StaticCell::new();
/// bMS vendor request id the host uses to fetch the MS-OS-2.0 descriptor set.
const MSOS_VENDOR_CODE: u8 = 0x01;
/// bVendorCode advertised in the WebUSB BOS capability (the GET-URL request id).
/// MUST differ from [`MSOS_VENDOR_CODE`]. No URL handler is wired (iLandingPage
/// = 0), so the host never issues it; it only populates the capability.
const WEBUSB_VENDOR_CODE: u8 = 0x02;

/// A stable device-interface GUID for the vendor interface, registered via an
/// MS-OS-2.0 registry-property feature. `CompatibleId = WINUSB` alone makes
/// Windows BIND WinUSB (Device Manager shows the device), but the WinUSB API and
/// the player's `nusb` client open an interface by its `DeviceInterfaceGUIDs`
/// registry value; without one, `claim_interface` fails with "Could not find
/// DeviceInterfaceGUIDs in registry". The exact GUID is arbitrary but must be
/// stable (one random v4 GUID, minted once).
const VENDOR_INTERFACE_GUID: &str = "{AAE4FE36-C75A-43C9-8338-A2D7190E673E}";

/// WebUSB Platform Capability payload (the bytes after the BOS dev-capability
/// header that `bos_capability` prepends): 1 reserved + the 16-byte WebUSB
/// platform UUID (3408b638-09a9-47a0-8bfd-a0768815b665) + bcdVersion 1.0 +
/// bVendorCode + iLandingPage(0). Mirrors embassy's `web_usb` class bytes.
const WEBUSB_BOS_CAP: [u8; 21] = [
    0x00, // reserved
    0x38,
    0xb6,
    0x08,
    0x34,
    0xa9,
    0x09,
    0xa0,
    0x47,
    0x8b,
    0xfd,
    0xa0,
    0x76,
    0x88,
    0x15,
    0xb6,
    0x65,
    0x00,
    0x01, // bcdVersion of WebUSB = 1.0
    WEBUSB_VENDOR_CODE,
    0x00, // iLandingPage: none
];

/// Run the USB device stack forever — its own task so it runs concurrently with
/// the storage bring-up and the `firmware::step` run loop.
#[embassy_executor::task]
async fn usb_task(mut device: UsbDevice<'static, UsbDriver>) -> ! {
    device.run().await
}

/// The bulk endpoints of the MSC interface, named via the driver's associated
/// types (the concrete OTG endpoint type is not worth spelling out).
type MscEpIn = <UsbDriver as embassy_usb::driver::Driver<'static>>::EndpointIn;
type MscEpOut = <UsbDriver as embassy_usb::driver::Driver<'static>>::EndpointOut;

/// Live device status the vendor control handler (#105) reports to the player.
/// USB enumerates before the SD mounts, so the handler reads these atomics rather
/// than capturing state at build time; `main` updates them after `mount_sd`.
static DEV_SD_PRESENT: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static DEV_SD_MOUNTED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static DEV_MSC_ACTIVE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static DEV_FS_ERROR: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static DEV_BLOCK_COUNT: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// Free space in 512-byte sectors, or `u32::MAX` when unknown (the vendor Storage
/// response then reports free as `FREE_UNKNOWN`). Set after mount from the FAT32
/// FSInfo hint (see `sd_free_sectors`).
static DEV_FREE_SECTORS: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(u32::MAX);

static MSC_CONTROL: StaticCell<MscControl> = StaticCell::new();
static VENDOR_CONTROL: StaticCell<VendorControl> = StaticCell::new();

// --- Over-USB firmware update: app-side DFU runtime interface (#103, ADR 0020) ---
// The USB device (hence the vendor handler holding the FirmwareState) outlives
// `start_usb`, so the flash accessor and the magic scratch live in `StaticCell`s —
// the same pattern as MSC_CONTROL / VENDOR_CONTROL. The update is driven over the
// vendor interface's `EnterDfu` command, so there is no embassy-usb-dfu runtime
// interface (a 2nd WinUSB interface breaks Windows composite enumeration).
type DfuFlash = Flash<'static, embassy_stm32::flash::Blocking>;
type DfuFlashMutex = BlockingMutex<NoopRawMutex, RefCell<DfuFlash>>;
type DfuStatePartition = BlockingPartition<'static, NoopRawMutex, DfuFlash>;
type AppFirmwareState = BlockingFirmwareState<'static, DfuStatePartition>;

static DFU_FLASH: StaticCell<DfuFlashMutex> = StaticCell::new();
static DFU_MAGIC: StaticCell<AlignedBuffer<WRITE_SIZE>> = StaticCell::new();

/// Handles the two MSC class control requests on the mass-storage interface:
/// **GET MAX LUN** (bRequest 0xFE → report one logical unit) and **Bulk-Only
/// Mass Storage Reset** (0xFF → acknowledge). `usbstor`/the OS issues GET MAX LUN
/// *before* any CBW; with no response embassy stalls it and the disk never
/// initialises (the drive is recognized but stays offline).
struct MscControl {
    iface: u8,
}
impl embassy_usb::Handler for MscControl {
    fn control_in<'a>(
        &'a mut self,
        req: embassy_usb::control::Request,
        buf: &'a mut [u8],
    ) -> Option<embassy_usb::control::InResponse<'a>> {
        use embassy_usb::control::{InResponse, Recipient, RequestType};
        if req.request_type == RequestType::Class
            && req.recipient == Recipient::Interface
            && req.index as u8 == self.iface
            && req.request == 0xFE
        {
            buf[0] = 0; // bMaxLUN = 0 → a single logical unit
            return Some(InResponse::Accepted(&buf[..1]));
        }
        None
    }
    fn control_out(
        &mut self,
        req: embassy_usb::control::Request,
        _data: &[u8],
    ) -> Option<embassy_usb::control::OutResponse> {
        use embassy_usb::control::{OutResponse, Recipient, RequestType};
        if req.request_type == RequestType::Class
            && req.recipient == Recipient::Interface
            && req.index as u8 == self.iface
            && req.request == 0xFF
        {
            return Some(OutResponse::Accepted);
        }
        None
    }
}

/// Answers the player's vendor control-IN requests on the WinUSB vendor interface
/// (#105): protocol version, device identity, storage, and diagnostics, serialized
/// with the shared `soul_usb_protocol` types. Pure reads of compile-time identity
/// and the live `DEV_*` status atomics, so it stays fast enough for the control
/// pipe. The command codes (0x10+) sit clear of the MS-OS (0x01) and WebUSB (0x02)
/// device-level vendor requests embassy answers.
struct VendorControl {
    iface: u8,
    /// Held so the `EnterDfu` command can mark the bootloader STATE for a firmware
    /// update (#103) before resetting. `mark_booted` was already called at startup.
    fw_state: AppFirmwareState,
}
impl embassy_usb::Handler for VendorControl {
    fn control_in<'a>(
        &'a mut self,
        req: embassy_usb::control::Request,
        buf: &'a mut [u8],
    ) -> Option<embassy_usb::control::InResponse<'a>> {
        use embassy_usb::control::{InResponse, Recipient, RequestType};
        if req.request_type != RequestType::Vendor
            || req.recipient != Recipient::Interface
            || req.index as u8 != self.iface
        {
            return None;
        }
        let cmd = soul_usb_protocol::Command::from_u8(req.request)?;
        // One scratch big enough for the largest response (DeviceInfo, 23 bytes).
        let mut scratch = [0u8; 32];
        let n = match cmd {
            soul_usb_protocol::Command::ProtocolVersion => {
                let b = soul_usb_protocol::protocol_version_bytes();
                scratch[..b.len()].copy_from_slice(&b);
                b.len()
            }
            soul_usb_protocol::Command::DeviceInfo => {
                let b = device_info().to_bytes();
                scratch[..b.len()].copy_from_slice(&b);
                b.len()
            }
            soul_usb_protocol::Command::Storage => {
                let b = storage_status().to_bytes();
                scratch[..b.len()].copy_from_slice(&b);
                b.len()
            }
            soul_usb_protocol::Command::Status => {
                let b = health_status().to_bytes();
                scratch[..b.len()].copy_from_slice(&b);
                b.len()
            }
            soul_usb_protocol::Command::EnterDfu => {
                // Mark the bootloader STATE for DFU and reboot into it (#103). Returns
                // no data — the host's transfer fails as the device resets. mark_dfu +
                // sys_reset are both safe, so the crate stays `#![forbid(unsafe_code)]`.
                if self.fw_state.mark_dfu().is_ok() {
                    obs::info!("dfu: EnterDfu — resetting into bootloader DFU mode");
                    cortex_m::peripheral::SCB::sys_reset();
                }
                obs::error!("dfu: mark_dfu failed; staying in application mode");
                return None;
            }
        };
        if buf.len() < n {
            return None;
        }
        buf[..n].copy_from_slice(&scratch[..n]);
        Some(InResponse::Accepted(&buf[..n]))
    }
}

/// The device-identity response (#105): firmware semver + git provenance from
/// `dap_core::identity`, the model, and the protocol version.
fn device_info() -> soul_usb_protocol::DeviceInfo {
    use dap_core::identity;
    let v = identity::FirmwareVersion::current();
    let (fw_major, fw_minor, fw_patch) = identity::semver_triple();
    let mut git_short = [0u8; soul_usb_protocol::GIT_SHORT_LEN];
    if let Some(sha) = v.git_sha {
        let bytes = sha.as_bytes();
        let n = bytes.len().min(soul_usb_protocol::GIT_SHORT_LEN);
        git_short[..n].copy_from_slice(&bytes[..n]);
    }
    soul_usb_protocol::DeviceInfo {
        protocol_version: soul_usb_protocol::PROTOCOL_VERSION,
        fw_major,
        fw_minor,
        fw_patch,
        fw_dirty: v.git_dirty,
        model: soul_usb_protocol::Model::Listener,
        hw_rev: 0,
        git_short,
    }
}

/// The storage response (#105): presence + total from the live block count. Free
/// space needs a FAT scan the control pipe cannot afford, so it is reported
/// unknown ([`soul_usb_protocol::Storage::FREE_UNKNOWN`]) until a cached
/// computation lands (a later refinement).
fn storage_status() -> soul_usb_protocol::Storage {
    use core::sync::atomic::Ordering::Relaxed;
    let blocks = DEV_BLOCK_COUNT.load(Relaxed) as u64;
    let free_sectors = DEV_FREE_SECTORS.load(Relaxed);
    let free_bytes = if free_sectors == u32::MAX {
        soul_usb_protocol::Storage::FREE_UNKNOWN
    } else {
        u64::from(free_sectors) * msc_scsi::BLOCK_SIZE as u64
    };
    soul_usb_protocol::Storage {
        present: DEV_SD_PRESENT.load(Relaxed),
        total_bytes: blocks * msc_scsi::BLOCK_SIZE as u64,
        free_bytes,
    }
}

/// The diagnostics response (#105), read from the live `DEV_*` status atomics.
fn health_status() -> soul_usb_protocol::Status {
    use core::sync::atomic::Ordering::Relaxed;
    soul_usb_protocol::Status {
        sd_present: DEV_SD_PRESENT.load(Relaxed),
        sd_mounted: DEV_SD_MOUNTED.load(Relaxed),
        usb_mass_storage_active: DEV_MSC_ACTIVE.load(Relaxed),
        filesystem_error: DEV_FS_ERROR.load(Relaxed),
    }
}

/// Write a Command Status Wrapper back to the host on the bulk-IN endpoint.
async fn send_csw(ep_in: &mut MscEpIn, tag: u32, residue: u32, status: CswStatus) {
    let mut csw = [0u8; msc_scsi::CSW_LEN];
    msc_scsi::write_csw(tag, residue, status, &mut csw);
    let _ = ep_in.write_transfer(&csw, false).await;
}

/// USB Mass Storage (#102): the Bulk-Only Transport pump, read-write.
///
/// Reads a CBW from bulk-OUT, dispatches it through the host-tested `msc-scsi`
/// core, performs the data phase (small responses, or raw SD blocks via
/// `vm.device()`), and returns a CSW on bulk-IN. READ(10) is served from the SD and
/// WRITE(10) writes to it. The host's OS filesystem driver is the single owner of the
/// FAT while the drive is mounted; the firmware does only raw LBA block I/O and keeps
/// no concurrent FAT cache, so host writes have no second writer to corrupt against.
/// (A later App playback loop that reads the FAT will need an explicit owner handoff.)
#[embassy_executor::task]
async fn msc_task(
    mut ep_in: MscEpIn,
    mut ep_out: MscEpOut,
    vm: &'static DevVolumeMgr,
    block_count: u32,
) -> ! {
    let mut scsi = Scsi::new(block_count);
    obs::info!(
        "msc: ready (read-write) {=u32} blocks (~{=u32} MB)",
        block_count,
        block_count / 2048
    );
    let mut cbw_buf = [0u8; 64];
    // Up to 16 blocks (8 KiB) per SD multi-block read — far fewer blocking SPI
    // commands than reading one block at a time, so bulk-IN doesn't crawl while
    // the host does 64 KiB READ(10)s.
    const CHUNK: usize = 16;
    let mut chunk: [Block; CHUNK] = core::array::from_fn(|_| Block::new());
    loop {
        ep_out.wait_enabled().await;
        let n = match ep_out.read(&mut cbw_buf).await {
            Ok(n) => n,
            Err(_) => continue,
        };
        let Some(cbw) = Cbw::parse(&cbw_buf[..n]) else {
            // Not a valid CBW — resync on the next packet (bring-up tolerant).
            continue;
        };
        match scsi.dispatch(&cbw) {
            Action::DataIn(data) => {
                let send = (data.len() as u32).min(cbw.data_transfer_len) as usize;
                let _ = ep_in.write_transfer(&data[..send], false).await;
                send_csw(
                    &mut ep_in,
                    cbw.tag,
                    cbw.data_transfer_len - send as u32,
                    CswStatus::Passed,
                )
                .await;
            }
            Action::Read { lba, blocks } => {
                let mut ok = lba.saturating_add(blocks) <= block_count;
                let mut cur = lba;
                let mut remaining = blocks;
                'read: while ok && remaining > 0 {
                    let n = remaining.min(CHUNK as u32) as usize;
                    if vm
                        .device(|dev| dev.read(&mut chunk[..n], BlockIdx(cur)))
                        .is_err()
                    {
                        ok = false;
                        break;
                    }
                    for b in &chunk[..n] {
                        if ep_in.write_transfer(&b.contents, false).await.is_err() {
                            ok = false;
                            break 'read;
                        }
                    }
                    cur += n as u32;
                    remaining -= n as u32;
                }
                let status = if ok {
                    CswStatus::Passed
                } else {
                    CswStatus::Failed
                };
                send_csw(&mut ep_in, cbw.tag, 0, status).await;
            }
            Action::Write { lba, blocks } => {
                // Receive the host's data-out as whole 512-byte blocks and write them
                // to the SD at `lba`. The host's OS filesystem driver is the SINGLE
                // owner of the FAT while the drive is mounted; the firmware does only
                // raw LBA block writes here and holds no concurrent FAT cache (the one
                // reader is this same task, and the App has no playback FAT loop yet),
                // so there is no second writer to corrupt against. Mirrors READ(10)'s
                // 16-block chunking in reverse.
                let mut ok = lba.saturating_add(blocks) <= block_count;
                let mut cur = lba;
                let mut remaining = blocks;
                'write: while ok && remaining > 0 {
                    let n = remaining.min(CHUNK as u32) as usize;
                    // Fill `n` blocks from bulk-OUT, one max-packet read at a time
                    // (512 is a multiple of the 64-byte FS packet, so blocks never
                    // split across a read).
                    for b in chunk[..n].iter_mut() {
                        let mut filled = 0usize;
                        while filled < msc_scsi::BLOCK_SIZE as usize {
                            match ep_out.read(&mut b.contents[filled..]).await {
                                Ok(0) | Err(_) => {
                                    ok = false;
                                    break 'write;
                                }
                                Ok(k) => filled += k,
                            }
                        }
                    }
                    if vm
                        .device(|dev| dev.write(&chunk[..n], BlockIdx(cur)))
                        .is_err()
                    {
                        ok = false;
                        break;
                    }
                    cur += n as u32;
                    remaining -= n as u32;
                }
                let status = if ok {
                    CswStatus::Passed
                } else {
                    CswStatus::Failed
                };
                send_csw(&mut ep_in, cbw.tag, 0, status).await;
            }
            Action::NoData(status) => {
                // The host may still have declared a data phase (e.g. a failed
                // data-IN command). Satisfy it — an empty short IN packet, or
                // drain the OUT data — before the CSW, or the host hangs / sees a
                // BOT phase error and the disk never comes online.
                match cbw.direction {
                    msc_scsi::Direction::In => {
                        let _ = ep_in.write_transfer(&[], false).await;
                    }
                    msc_scsi::Direction::Out => {
                        let mut scratch = [0u8; 64];
                        let mut got = 0u32;
                        while got < cbw.data_transfer_len {
                            match ep_out.read(&mut scratch).await {
                                Ok(k) => got += k as u32,
                                Err(_) => break,
                            }
                        }
                    }
                    msc_scsi::Direction::None => {}
                }
                send_csw(&mut ep_in, cbw.tag, cbw.data_transfer_len, status).await;
            }
        }
    }
}

/// Build the USB device from `dap_core::identity` and spawn its run task.
fn start_usb(
    spawner: &Spawner,
    otg: Peri<'static, peripherals::USB_OTG_HS>,
    dp: Peri<'static, peripherals::PA12>,
    dm: Peri<'static, peripherals::PA11>,
    flash: Peri<'static, peripherals::FLASH>,
) -> (MscEpIn, MscEpOut) {
    use dap_core::identity;

    // The USB pins are declared once in the dev-board profile (ADR 0007); log them
    // at boot so the firmware<->wiring record lives in one place (parity with SD).
    for dpin in devboard::USB_CN13 {
        obs::info!(
            "usb: pin {=str} = {=str} ({=str})",
            dpin.signal,
            dpin.pin,
            dpin.header
        );
    }

    // The NUCLEO-H7A3ZI-Q is bus-powered via ST-LINK with no reliable VBUS sense
    // wired (SB21), so disable VBUS detection or the device never sees "powered".
    let mut driver_cfg = usb::Config::default();
    driver_cfg.vbus_detection = false;
    let driver = usb::Driver::new_fs(otg, Irqs, dp, dm, USB_EP_OUT.init([0; 256]), driver_cfg);

    // Serial number = hex of the STM32 96-bit UID, leaked to `'static` for the
    // string descriptor (built by the host-tested `identity::serial_from_uid`).
    let serial: &'static str = USB_SERIAL
        .init(identity::serial_from_uid(&embassy_stm32::uid::uid()))
        .as_str();

    let mut cfg = embassy_usb::Config::new(identity::VID, identity::PID);
    cfg.manufacturer = Some(identity::MANUFACTURER);
    cfg.product = Some(identity::PRODUCT);
    cfg.serial_number = Some(serial);
    cfg.device_release = identity::bcd_device_current();
    // cfg.bcd_usb defaults to UsbVersion::TwoOne (0x0210 == identity::BCD_USB) —
    // the USB 2.1 level the WebUSB / MS-OS-2.0 BOS descriptors (Step B) require.
    cfg.max_packet_size_0 = 64;
    cfg.self_powered = false;

    let mut builder = Builder::new(
        driver,
        cfg,
        USB_CONFIG_DESC.init([0; 256]),
        USB_BOS_DESC.init([0; 256]),
        USB_MSOS_DESC.init([0; 512]),
        USB_CONTROL_BUF.init([0; 128]),
    );

    // --- WebUSB + WinUSB vendor interface (Linux / macOS / Windows) -------
    // One vendor-class (0xFF) function the player's WebUSB channel binds to.
    // Built manually (not `WebUsb::configure`) so the MS-OS-2.0 WINUSB CompatibleId
    // is attached at the **function** level: on a COMPOSITE device (vendor + MSC)
    // the CompatibleId MUST live in a function subset scoped to this interface, or
    // Windows tries to claim the whole device — including the MSC interface — and
    // the vendor interface fails to bind (shows "Error" in Device Manager). The
    // WebUSB BOS platform capability makes the device discoverable to Chrome
    // WebUSB on all three OSes (the vendor interface is directly libusb-accessible
    // on Linux/macOS). `bcdUSB = 2.1` (set above) is what makes the host fetch the
    // BOS + MS-OS descriptors. embassy answers the MS-OS vendor request
    // (MSOS_VENDOR_CODE) automatically; there is no landing-page URL handler (the
    // player connects via `requestDevice`, which needs only the BOS capability).
    builder.msos_descriptor(windows_version::WIN8_1, MSOS_VENDOR_CODE);
    let vendor_iface = {
        let mut func = builder.function(0xFF, 0x00, 0x00);
        func.msos_feature(msos::CompatibleIdFeatureDescriptor::new("WINUSB", ""));
        // Register a DeviceInterfaceGUID so the WinUSB API (and the player's nusb
        // client) can open this interface, not just bind WinUSB to it.
        func.msos_feature(msos::RegistryPropertyFeatureDescriptor::new(
            "DeviceInterfaceGUIDs",
            msos::PropertyData::RegMultiSz(&[VENDOR_INTERFACE_GUID]),
        ));
        let mut iface = func.interface();
        let num = iface.interface_number().0;
        let mut alt = iface.alt_setting(0xFF, 0x00, 0x00, None);
        alt.bos_capability(
            embassy_usb::descriptor::capability_type::PLATFORM,
            &WEBUSB_BOS_CAP,
        );
        num
    };

    // --- Mass Storage interface (#102) -----------------------------------
    // A second function: USB Mass Storage, SCSI transparent command set,
    // Bulk-Only Transport (class 0x08 / subclass 0x06 / protocol 0x50), with one
    // bulk-IN + one bulk-OUT endpoint (64-byte FS packets). Windows/macOS/Linux
    // bind their native mass-storage driver to it. The endpoints are handed to
    // `msc_task` (spawned once the SD has mounted) to run the BOT pump.
    let (msc_in, msc_out, msc_iface) = {
        let mut func = builder.function(0x08, 0x06, 0x50);
        let mut iface = func.interface();
        let num = iface.interface_number().0;
        let mut alt = iface.alt_setting(0x08, 0x06, 0x50, None);
        let ep_in = alt.endpoint_bulk_in(None, 64);
        let ep_out = alt.endpoint_bulk_out(None, 64);
        (ep_in, ep_out, num)
    };
    // Register the MSC class control handler (GET MAX LUN / reset) — required for
    // the host to bring the disk online.
    builder.handler(MSC_CONTROL.init(MscControl { iface: msc_iface }));

    // Firmware-update plumbing (#103, ADR 0020). Confirm the trial boot so the
    // bootloader will not roll this image back, and keep the FirmwareState so the
    // vendor `EnterDfu` command can mark the bootloader STATE + reset into DFU mode.
    // The update is triggered over the VENDOR interface, NOT a separate USB DFU
    // interface: a 2nd WinUSB interface makes Windows drop the whole composite device
    // (empirically — the device enumerates then disappears). The bootloader's own DFU
    // mode is a clean single-interface device, so it is unaffected.
    let dfu_flash: &'static DfuFlashMutex =
        DFU_FLASH.init(BlockingMutex::new(RefCell::new(Flash::new_blocking(flash))));
    let dfu_cfg = FirmwareUpdaterConfig::from_linkerfile_blocking(dfu_flash, dfu_flash);
    let dfu_magic = DFU_MAGIC.init(AlignedBuffer([0u8; WRITE_SIZE]));
    let mut fw_state = BlockingFirmwareState::from_config(dfu_cfg, &mut dfu_magic.0);
    if fw_state.mark_booted().is_err() {
        obs::warn!("dfu: mark_booted failed (bootloader may roll back a trial image)");
    }

    // Register the vendor control handler (#105 + #103): version / storage /
    // diagnostics reads, plus the EnterDfu update trigger, on the WinUSB vendor
    // interface.
    builder.handler(VENDOR_CONTROL.init(VendorControl {
        iface: vendor_iface,
        fw_state,
    }));

    let device = builder.build();
    // embassy-executor 0.10: calling the task fn claims a pool slot and returns
    // `Result<SpawnToken, _>`; `Spawner::spawn(token)` then enqueues it (`-> ()`).
    // Our pool holds one, so this only fails if `start_usb` is called twice.
    match usb_task(device) {
        Ok(token) => {
            spawner.spawn(token);
            obs::info!(
                "usb: device up — {=str} VID={=u16:04X} PID={=u16:04X} serial={=str}",
                identity::PRODUCT,
                identity::VID,
                identity::PID,
                serial
            );
        }
        Err(_) => obs::error!("usb: task pool exhausted; device not started"),
    }
    (msc_in, msc_out)
}

#[cfg(all(feature = "display-bringup", not(feature = "eink-bench")))]
mod display_bringup;

#[cfg(feature = "eink-bench")]
mod eink_bench;

/// Real e-ink display pipeline (normal product boot). The dev harnesses above own the
/// panel instead when their feature is on, so this is compiled out then.
#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
mod display;

/// Real GPIO controls (B1 USER button now; rotary encoder later). Always compiled —
/// it is the `Controls` port the App holds regardless of the active display harness.
mod controls;

/// The e-ink driver (incl. its 16.8 KiB framebuffer) lives in this static, not on the
/// main-task stack — see the build site in `main`.
#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
static EPD_CELL: StaticCell<display::BoardEpd> = StaticCell::new();

/// A fixed timestamp source for the FAT layer. FAT records a write time on every
/// file it creates/modifies; this firmware only opens files read-only, so the value
/// is never written to the card — a constant is correct and avoids pulling an RTC
/// into the storage path. Used by the real `App` storage.
struct FixedTime;
impl TimeSource for FixedTime {
    fn get_timestamp(&self) -> Timestamp {
        Timestamp {
            year_since_1970: 55,
            zero_indexed_month: 0,
            zero_indexed_day: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Storage: a THIN board adapter + the reused `storage-fat32` logic.
//
// The split that matters for "change configs, not logic, for production": the ONLY
// storage code specific to this dev board is `mount_sd` and the type aliases just
// below — they name this board's SPI peripheral and pins and build the SD card as a
// `BlockDevice`. Everything the firmware does with files afterwards — resolve a
// track, open it, read/seek the decodable byte stream — lives in the board-agnostic
// `storage-fat32` crate (`SdStorage`/`SdSource`) and the decoders, and is reused
// verbatim. Moving to the production board, or swapping the SPI PmodMicroSD for
// native 4-bit SDMMC, changes `mount_sd` + these aliases and nothing downstream.
// ---------------------------------------------------------------------------

/// The concrete block device for THIS board's wiring: an SPI SD card on SPI3, pins
/// from `dap_hw_spec::devboard::SD_SPI3` (CN8 SDMMC row — PC10 SCK / PC12 MOSI /
/// PC11 MISO, CS = PC9), behind an `ExclusiveDevice`. Production redefines these
/// aliases; `SdStorage<DevSdCard, FixedTime>` downstream stays identical.
type DevSpiBus = Spi<'static, Blocking, Master>;
type DevSpiDevice = ExclusiveDevice<DevSpiBus, Output<'static>, Delay>;
type DevSdCard = SdCard<DevSpiDevice, Delay>;
type DevVolumeMgr = VolumeManager<DevSdCard, FixedTime>;

/// The `VolumeManager` must outlive every `SdStorage`/`SdSource` built from it (they
/// hold `&'static` to it), so it lives in a `StaticCell` — the `APP_CELL`/`SCRATCH`
/// pattern. `TRACK_NAME`/`TRACK_NAMES` back the one discovered track name below.
static VOLUME_MGR: StaticCell<DevVolumeMgr> = StaticCell::new();
static TRACK_NAME: StaticCell<[u8; 12]> = StaticCell::new();
static TRACK_NAMES: StaticCell<[&'static str; 1]> = StaticCell::new();

/// Number of 4 KiB `CachedSource` blocks the device library caches (32 KiB static,
/// inside `LIBRARY_CELL`). The `SdSource`'s own 512 B sector buffer is NOT enough:
/// every `IndexReader` field access seeks before reading, and `SdSource`
/// invalidates its buffer on every seek — so at `N = 0` each `resolve` re-fetches a
/// sector over SPI, and an unchanged browse window is re-read in full on every
/// render. `N = 8` holds the browse working set resident, collapsing a repeated
/// 8-row window from ~650 physical reads / 20 renders to ~3 (measured by dap-core's
/// `block_cache_eliminates_repeated_window_reads`).
const LIBRARY_CACHE_BLOCKS: usize = 8;

/// The device music library, read from the card-baked `.soulidx` catalog over an
/// [`storage_fat32::SdSource`] on its index file, block-cached by
/// [`LIBRARY_CACHE_BLOCKS`]. Lives in a `StaticCell` because it outlives the main
/// loop and is borrowed into `firmware::step` every tick (an un-baked card falls
/// back to a fixture instead).
type DapLibrary = dap_core::sd_library::SdLibrary<
    storage_fat32::SdSource<DevSdCard, FixedTime>,
    LIBRARY_CACHE_BLOCKS,
>;
static LIBRARY_CELL: StaticCell<DapLibrary> = StaticCell::new();

/// The SPI clock the card is actually running at after `mount_sd` (the run clock if the
/// post-init re-clock verified, else the init clock), so the bench can disclose the real
/// number.
static ACTIVE_SD_HZ: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(dap_hw_spec::devboard::SD_SPI_INIT_HZ);

/// **The board adapter.** Build the microSD block device from this board's SPI3
/// wiring and return a `&'static VolumeManager` over it. Returns `None` (after
/// logging) if the card doesn't answer over SPI, so a miswire can't HardFault the
/// board. This is the one function production overrides for different pins or a
/// different SD peripheral. 400 kHz is the SD-spec-safe init clock (slow but correct
/// for a "does it mount" bring-up; a later increment bumps the bus post-init).
/// Bounded "does a card answer on MISO?" probe, run BEFORE handing the bus to
/// embedded-sdmmc's `acquire` — which can spin forever (its internal "receive until
/// not 0xFF" waits never return when MISO reads a constant idle level, i.e. no card,
/// a dead MISO/CS wire, or a mis-ordered signal jumper). Sends CMD0 (GO_IDLE_STATE)
/// up to `TRIES` times and looks for the R1 idle token `0x01`. This is the bus
/// "timeout": it never blocks longer than `TRIES` short transfers, so a clean
/// `false` lets the boot log a wiring hint and park instead of hanging. CMD0 is
/// idempotent, so embedded-sdmmc's own acquire re-runs it cleanly afterwards.
fn card_responds(spi_dev: &mut DevSpiDevice) -> bool {
    use embedded_hal::spi::SpiDevice as _;
    const TRIES: usize = 32;
    // ~80 clocks of all-ones to let the card wake into SPI mode.
    let _ = spi_dev.transfer(&mut [0u8; 10], &[0xFF; 10]);
    for _ in 0..TRIES {
        // CMD0: 0x40 | 0, arg 0x00000000, CRC 0x95; trailing 0xFF clock R1 out in-transaction.
        let tx: [u8; 14] = [
            0x40, 0x00, 0x00, 0x00, 0x00, 0x95, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        ];
        let mut rx = [0u8; 14];
        if spi_dev.transfer(&mut rx, &tx).is_ok() && rx.iter().skip(6).any(|&b| b == 0x01) {
            return true;
        }
    }
    false
}

fn mount_sd(spi: DevSpiBus, cs: Output<'static>) -> Option<&'static DevVolumeMgr> {
    // `ExclusiveDevice::new` only fails if setting CS high fails; an embassy `Output`
    // is infallible (`Error = Infallible`), so the `Err` arm is unreachable — handled
    // with an empty match rather than `unwrap`, so there is no panic path.
    let mut spi_dev = match ExclusiveDevice::new(spi, cs, Delay) {
        Ok(dev) => dev,
        Err(e) => match e {},
    };
    // Bounded presence probe before embedded-sdmmc's (potentially-hanging) acquire.
    // A non-answering bus here is almost always a signal-jumper fault on the hand-wired
    // rig (power is separate), so name the exact pins to check.
    if !card_responds(&mut spi_dev) {
        obs::error!(
            "sd: no CMD0/R1 response after probe — card not answering on MISO. Check SPI signal \
             jumpers: CS=PC9(CN8-4) SCK=PC10(CN8-6) MISO=PC11(CN8-8) MOSI=PC12(CN8-10), and that \
             the card is seated. Power is OK if the 3V3 rail reads ~3.3 V. Parking."
        );
        return None;
    }
    let sdcard = SdCard::new(spi_dev, Delay);
    match sdcard.num_bytes() {
        Ok(bytes) => obs::info!("sd: card detected over SPI — ~{=u64} MB", bytes / 1_048_576),
        Err(e) => {
            obs::error!(
                "sd: no card over SPI — check wiring / CS / 3V3 power: {}",
                defmt::Debug2Format(&e)
            );
            return None;
        }
    }
    // Card initialised at the init clock (num_bytes ran the identification sequence).
    // Raise SPI to the run clock for throughput, then VERIFY with a raw multi-block read
    // (4 blocks — stresses sustained clocking on the hand-wired bus, not just one transfer)
    // (embedded-sdmmc keeps CRC on): a failure means the jumper wiring can't sustain it,
    // so fall back to the init clock rather than risk corrupt reads. Done BEFORE the card
    // moves into the VolumeManager (which then owns the SpiDevice). See ADR 0007 /
    // dap_hw_spec::devboard for the declared clocks.
    let mut run_cfg = SpiConfig::default();
    run_cfg.frequency = Hertz(devboard::SD_SPI_RUN_HZ);
    let mut active_hz = devboard::SD_SPI_INIT_HZ;
    if sdcard.spi(|dev| dev.bus_mut().set_config(&run_cfg)).is_ok() {
        let mut probe: [Block; 4] = core::array::from_fn(|_| Block::new());
        if sdcard.read(&mut probe, BlockIdx(0)).is_ok() {
            active_hz = devboard::SD_SPI_RUN_HZ;
            obs::info!("sd: SPI re-clocked to {=u32} Hz (verified)", active_hz);
        } else {
            let mut init_cfg = SpiConfig::default();
            init_cfg.frequency = Hertz(devboard::SD_SPI_INIT_HZ);
            let _ = sdcard.spi(|dev| dev.bus_mut().set_config(&init_cfg));
            obs::warn!(
                "sd: run clock {=u32} Hz failed verify — fell back to {=u32} Hz",
                devboard::SD_SPI_RUN_HZ,
                devboard::SD_SPI_INIT_HZ
            );
        }
    } else {
        obs::warn!("sd: SPI set_config failed; staying at init clock");
    }
    ACTIVE_SD_HZ.store(active_hz, core::sync::atomic::Ordering::Relaxed);
    Some(VOLUME_MGR.init(VolumeManager::new(sdcard, FixedTime)))
}

/// Best-effort free space in 512-byte sectors, from the FAT32 FSInfo sector
/// (#105). Raw-reads the MBR, the boot sector (BPB), then FSInfo through the same
/// shared block device `msc_task` reads through. Returns `None` when the layout
/// is not recognisable FAT32-with-FSInfo or the free count is marked unknown; the
/// vendor `Storage` response then reports free as unknown. The free count is a
/// hint the OS maintains (not a FAT scan), so one boot-time read is cheap.
fn sd_free_sectors(vm: &DevVolumeMgr) -> Option<u32> {
    let mut block = [Block::new()];

    // MBR (LBA 0): need the 0x55AA signature, then partition 0's start LBA (a
    // superfloppy with no partition table reads start 0 and still works below).
    vm.device(|dev| dev.read(&mut block, BlockIdx(0))).ok()?;
    let mbr = &block[0].contents;
    if mbr[510] != 0x55 || mbr[511] != 0xAA {
        return None;
    }
    let part_start = u32::from_le_bytes([mbr[0x1C6], mbr[0x1C7], mbr[0x1C8], mbr[0x1C9]]);

    // Boot sector / BPB.
    vm.device(|dev| dev.read(&mut block, BlockIdx(part_start)))
        .ok()?;
    let bpb = &block[0].contents;
    let bytes_per_sector = u16::from_le_bytes([bpb[0x0B], bpb[0x0C]]);
    let sectors_per_cluster = u32::from(bpb[0x0D]);
    let fsinfo_sector = u16::from_le_bytes([bpb[0x30], bpb[0x31]]);
    if bytes_per_sector != 512 || sectors_per_cluster == 0 || fsinfo_sector == 0 {
        return None;
    }

    // FSInfo: validate both signatures, then read the free-cluster count.
    vm.device(|dev| dev.read(&mut block, BlockIdx(part_start + u32::from(fsinfo_sector))))
        .ok()?;
    let fsi = &block[0].contents;
    let lead = u32::from_le_bytes([fsi[0], fsi[1], fsi[2], fsi[3]]);
    let structsig = u32::from_le_bytes([fsi[0x1E4], fsi[0x1E5], fsi[0x1E6], fsi[0x1E7]]);
    if lead != 0x4161_5252 || structsig != 0x6141_7272 {
        return None;
    }
    let free_clusters = u32::from_le_bytes([fsi[0x1E8], fsi[0x1E9], fsi[0x1EA], fsi[0x1EB]]);
    if free_clusters == 0xFFFF_FFFF {
        return None;
    }
    Some(free_clusters.saturating_mul(sectors_per_cluster))
}

/// Best-effort: write/refresh `device.json` at the FAT root so a desktop (or a
/// person with a file explorer) can read the device name + firmware version off
/// the card — the Rockbox `rockbox-info.txt` pattern, no USB protocol needed.
///
/// Non-fatal by design: any failure is logged and the board boots on (identity
/// on the card must never block playback). The rendered JSON is bounded by
/// `identity::DEVICE_JSON_BUF` (the render buffer); a too-small render or a
/// full-card write/close failure is caught here. A hard pre-write free-space gate
/// (reserve enforcement against `identity::DEVICE_FILE_RESERVE_BYTES`) needs a
/// storage-fat32 enhancement and is deferred with the Player import flow — see
/// docs/superpowers/specs/2026-12-17-usb-device-identity-design.md.
///
/// The `firmware` field reports `dap-core`'s version — the identity/version
/// source of truth this crate is built against — not the board binary's crate
/// version (both are `0.1.0` today).
///
/// Runs BEFORE `SdStorage` takes volume 0 (embedded-sdmmc won't open a volume
/// twice): it opens, writes, and closes its own volume handle so the storage
/// bring-up below can reopen volume 0 cleanly — the same ordering the `bench`
/// feature already observes.
/// Best-effort write/refresh of a small file at the FAT root (the boot "brand"
/// files). Opens the root, creates-or-truncates `name`, writes `bytes`, and
/// commits on close — `embedded-sdmmc` only persists the directory entry (length)
/// on `close_file`, so success is logged only when BOTH write and close succeed.
/// Non-fatal: identity/branding on the card must never block boot. Runs BEFORE
/// `SdStorage`/MSC take volume 0 (embedded-sdmmc won't open a volume twice).
fn write_card_file(vm: &'static DevVolumeMgr, name: &str, bytes: &[u8]) {
    let Ok(volume) = vm.open_raw_volume(VolumeIdx(0)) else {
        obs::warn!("card: no FAT32 volume to write {=str}", name);
        return;
    };
    let Ok(root) = vm.open_root_dir(volume) else {
        obs::warn!("card: could not open root dir to write {=str}", name);
        let _ = vm.close_volume(volume);
        return;
    };
    match vm.open_file_in_dir(root, name, Mode::ReadWriteCreateOrTruncate) {
        Ok(file) => {
            let wrote = vm.write(file, bytes);
            let closed = vm.close_file(file);
            match (wrote, closed) {
                (Ok(()), Ok(())) => {
                    obs::info!("card: wrote {=str} ({=usize} B)", name, bytes.len())
                }
                (Err(_), _) => {
                    obs::warn!("card: {=str} write failed (card full or read-only?)", name)
                }
                (Ok(()), Err(_)) => {
                    obs::warn!("card: {=str} not committed (close/flush failed)", name)
                }
            }
        }
        Err(_) => obs::warn!("card: could not create {=str} at the FAT root", name),
    }
    let _ = vm.close_dir(root);
    let _ = vm.close_volume(volume);
}

/// Write/refresh `device.json` (the identity + version file) at the FAT root.
fn write_device_json(vm: &'static DevVolumeMgr) {
    use dap_core::identity;

    let uid = embassy_stm32::uid::uid();
    let id = identity::UsbIdentity::new(
        identity::bcd_device_current(),
        identity::serial_from_uid(&uid),
    );
    let ver = identity::FirmwareVersion::current();
    let mut json = heapless::String::<{ identity::DEVICE_JSON_BUF }>::new();
    if identity::device_json(&id, &ver, &mut json).is_err() {
        obs::warn!("identity: device.json exceeded buffer; not written");
        return;
    }
    write_card_file(vm, identity::DEVICE_JSON_PATH, json.as_bytes());
}

/// Brand the card so Windows Explorer ("This PC") shows the drive as the product
/// name rather than the raw FAT volume label. `autorun.inf`'s `label=` sets the
/// drive's display name and — unlike the FAT volume label — is NOT capped at 11
/// characters; `icon=` points at the card's existing `autorun.ico`. (Autorun
/// *execution* is disabled on modern Windows; only `label`/`icon` are honored,
/// and on Win10 1903+ the icon may be overridden by downloaded device metadata —
/// the label still shows.) `AUTORUN.INF` is 8.3-legal, so embedded-sdmmc can write
/// it. The label text is `identity::PRODUCT`, the one source of truth.
fn write_autorun_inf(vm: &'static DevVolumeMgr) {
    use core::fmt::Write as _;
    let mut s = heapless::String::<96>::new();
    let _ = write!(
        s,
        "[autorun]\r\nlabel={}\r\nicon=autorun.ico\r\n",
        dap_core::identity::PRODUCT
    );
    write_card_file(vm, "AUTORUN.INF", s.as_bytes());
}

/// Bring-up enumeration: list the root directory over RTT (so we can see the card's
/// real contents) and capture the first readable file's 8.3 name, returned as the
/// `&'static` name list `SdStorage` resolves `open(0)` against. This is a dev
/// diagnostic — production resolves tracks through the on-card catalog (see
/// `storage-fat32`'s `SdStorage` doc), not the first file it happens to find.
fn list_and_pick_first(vm: &'static DevVolumeMgr) -> Option<&'static [&'static str]> {
    let Ok(volume) = vm.open_raw_volume(VolumeIdx(0)) else {
        obs::error!("sd: no FAT32 volume at index 0 (is the card formatted FAT32?)");
        return None;
    };
    let Ok(root) = vm.open_root_dir(volume) else {
        obs::error!("sd: could not open root directory");
        let _ = vm.close_volume(volume);
        return None;
    };

    obs::info!("sd: root directory —");
    let mut name_buf = [0u8; 12];
    let mut name_len = 0usize;
    let mut entries = 0u32;
    let _ = vm.iterate_dir(root, |entry| {
        entries += 1;
        obs::info!(
            "sd:   {=u32:03}  {}  {=u32} B",
            entries,
            defmt::Display2Format(&entry.name),
            entry.size
        );
        if name_len == 0
            && !entry.attributes.is_directory()
            && !entry.attributes.is_volume()
            && entry.size > 0
        {
            name_len = render_8_3(&entry.name, &mut name_buf);
        }
        core::ops::ControlFlow::Continue(())
    });
    obs::info!("sd: {=u32} entries in root", entries);
    let _ = vm.close_dir(root);
    let _ = vm.close_volume(volume);

    if name_len == 0 {
        return None;
    }
    // Promote the chosen name to `&'static` so it can back the `&'static` name list.
    let stored: &'static [u8; 12] = &*TRACK_NAME.init(name_buf);
    let name = core::str::from_utf8(&stored[..name_len]).ok()?;
    Some(TRACK_NAMES.init([name]))
}

/// Render an `embedded_sdmmc::ShortFileName` as `BASE.EXT` 8.3 text into `out`,
/// returning the byte length. `base_name()`/`extension()` are already space-trimmed.
fn render_8_3(name: &ShortFileName, out: &mut [u8; 12]) -> usize {
    let mut i = 0;
    for &b in name.base_name() {
        if i < 8 {
            out[i] = b;
            i += 1;
        }
    }
    let ext = name.extension();
    if !ext.is_empty() && i < out.len() {
        out[i] = b'.';
        i += 1;
        for &b in ext {
            if i < out.len() {
                out[i] = b;
                i += 1;
            }
        }
    }
    i
}

// Phase B (see docs/plans/2026-11-17-firmware-selfimproving-loop-roadmap.md):
// this board now constructs the REAL `App` -- audio + power + controls +
// display, all five ports wired -- and drives it through
// `dap_core::firmware::step`, the exact same run-loop function
// `dap-sim/tests/firmware_step.rs` drives on the host. No real hardware
// exists yet for audio/display/controls/power (SAI/I2S DMA, the e-ink SPI panel,
// the wheel/button GPIOs, the fuel-gauge I2C -- all Phase E), so those four ports
// are `dap_core::stub` placeholders for now; each is replaced by a real driver,
// independently, as hardware comes online. STORAGE is already real -- the SD card
// works, so this board wires the `storage-fat32` `SdStorage` below. This supersedes
// the old smoke test (a bare `soul_audio_core::open()` call on bogus bytes):
// `AudioPlayer::pump`'s real call chain -- `Engine::poll_open` ->
// `soul_audio_core::open_seekable` -> every format decoder behind `AnyDecoder` --
// is reachable from `main` below and now runs against the real card (the queued
// track 0 is the card's first readable file, which may not be audio -- see the
// SCRATCH note), forcing strictly MORE real code into the linked ELF.

/// Gapless preload depth -- 0 = single resident decoder; gapless comes from
/// the output ring at a track reopen (the Rockbox model), not a second
/// preloaded decoder. Matches every `dap-sim` fixture's real value (see
/// e.g. `dap/sim/tests/device_headless.rs`).
const PRELOAD: usize = 0;

/// The externalized decoder scratch `AudioPlayer`/`App` take per track open
/// (see `soul_audio_core::decoder_scratch_len`) -- a `StaticCell`-backed static,
/// the sound (no `unsafe`) way to hand out a real `&'static mut [i32]` with no
/// allocator (same pattern `dap-sim`'s `tests/static_placement.rs`'s `PLAYER_CELL`).
///
/// `AudioPlayer::pump` evaluates `scratch_fn` eagerly, as an argument to
/// `open_seekable`, once `Storage::open` succeeds. With the real `SdStorage` wired,
/// `open(0)` succeeds, so `board_scratch()` IS called -- exactly once, on the first
/// pump -- just before `open_seekable`'s format probe rejects the non-audio track 0
/// (the card's first readable file, e.g. `AUTORUN.INF`). The engine then latches that
/// failed open (`pending` stays set), so track 0 is never re-opened and
/// `board_scratch` is not called again; the board runs steadily (verified on hardware).
///
/// CAVEAT before real playback: `board_scratch` is `StaticCell::init`, which panics
/// if called twice. It survives today only because that one call is the only one; a
/// real audio track that advances or loops would open again, re-enter `scratch_fn`,
/// and panic. The scratch must become reusable across opens before playback lands --
/// as must `AudioPlayer::pump` abandoning a failed open, since it currently leaves
/// `pending` latched and the queue cannot advance past a bad track. Tracked as follow-ups.
static SCRATCH: StaticCell<[i32; soul_audio_core::decoder_scratch_len()]> = StaticCell::new();

fn board_scratch() -> &'static mut [i32] {
    SCRATCH.init([0; soul_audio_core::decoder_scratch_len()])
}

/// Park the executor forever after a fatal bring-up error, keeping the RTT link (and
/// its logged reason) alive. Diverges (`-> !`) so it satisfies a `let ... else` /
/// no-value match arm; it sleeps rather than busy-loops so the core stays idle.
async fn park() -> ! {
    loop {
        Timer::after(Duration::from_secs(3600)).await;
    }
}

/// This board's real storage port: the reused `storage-fat32` adapter over this
/// board's SPI SD card (`DevSdCard`). Production swaps the block device and keeps
/// `SdStorage` identical.
type DapStorage = SdStorage<DevSdCard, FixedTime>;

/// The real `App`, generic over the board's five ports. Storage is the real
/// `SdStorage` now (Phase E, storage slice); audio/power/controls/display remain
/// `dap_core::stub` placeholders until their drivers land.
/// The board's Display port: the real `display::BoardDisplay` in the normal build,
/// `StubDisplay` when a dev harness (display-bringup / eink-bench) owns the panel.
#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
type DapDisplay = display::BoardDisplay;
#[cfg(any(feature = "display-bringup", feature = "eink-bench"))]
type DapDisplay = StubDisplay;

#[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
fn make_display() -> DapDisplay {
    display::BoardDisplay
}
#[cfg(any(feature = "display-bringup", feature = "eink-bench"))]
fn make_display() -> DapDisplay {
    StubDisplay
}

type Dap = App<
    StubSink,
    DapStorage,
    &'static mut [i32],
    StubPower,
    controls::BoardControls,
    DapDisplay,
    PRELOAD,
>;

/// `App` is large -- it holds an `AudioPlayer` holding a full `AnyDecoder`
/// by value -- so it is built once at boot and moved into static storage via
/// `StaticCell`, the same pattern as `SCRATCH` above and `dap-sim`'s
/// `tests/static_placement.rs`'s `PLAYER_CELL`.
///
/// `main` builds it with `StaticCell::init_with` (below), which constructs `App`
/// in-place inside `APP_CELL`'s storage — the documented guidance for a big `T`
/// (plain `init` would construct on `main`'s stack and move, relying on RVO/NRVO
/// the language does not guarantee; `init_with`'s closure removes that dependence).
///
/// Where the stack lives, MEASURED (rust-lld, `--features hardware`, `llvm-nm`
/// on the linked ELF -- not the 128 KB DTCM an earlier note here assumed):
/// `memory.x` maps a single RAM region, the 1 MB AXI SRAM, and cortex-m-rt puts
/// the stack at the top of it. So the "put the main stack in AXI SRAM, not DTCM"
/// recommendation (`dap-sim/tests/stack_highwater.rs`) is already in force here.
/// This board's real `App` -- `App<stubs, SdStorage, &'static mut [i32], PRELOAD = 0>` --
/// is ~201 KiB (206240 B, `size_of::<Dap>()` measured on hardware 2026-12-16;
/// `dap-arch-tests`' `component_footprint_roster` measures the nearly-identical
/// `StubStorage` variant), `SCRATCH` is 256 KiB, and total static storage ~457 KiB
/// leaves ~567 KiB of stack headroom. NOTE: that headroom is only usable because
/// `App` is built IN PLACE (see the `init_with` call site + `dap/Cargo.toml`'s dev
/// `opt-level = 3` override) — a debug/no-RVO build materialises all 201 KiB on the
/// stack during construction and HardFaults at boot (diagnosed 2026-12-16).
///
/// On-target runtime stack high-water is now MEASURED, not just reasoned about:
/// `tools/mcu-stackprobe` runs the real open->decode->pump path under QEMU
/// (`mps2-an500`, Cortex-M7) with stack-painting. The worst-case track-open
/// transient (Matroska-FLAC) is ~219 KiB of stack growth below the call site as
/// of the pin bump to soul-audio-core #111 + #113 (it was ~297) -- it fits the
/// ~567 KiB headroom with ~348 KiB to spare. (An earlier revision of
/// this note cited a ~1 MB figure from that harness; that was a measurement bug --
/// it counted the probe's own `main` frame by measuring depth from the top of RAM
/// instead of growth below the call site -- fixed 2026-11-19, see
/// `docs/plans/2026-11-19-flac-stack-externalization.md`.) The remaining caveat:
/// as Phase E swaps the zero-size stub ports for real drivers (an e-ink
/// framebuffer, DMA audio rings), their statics eat into that 592 KiB headroom.
/// `dap-arch-tests`' `board_static_footprint_leaves_stack_room_in_linked_axi_sram`
/// guards that the board's dominant statics (this `App` + the decoder scratch)
/// plus the `STACK_RESERVE_BYTES` stack reserve still fit the 1 MB AXI SRAM
/// `memory.x` actually links (NOT the wider 1152 KB `USER_SRAM` the region
/// budgets use) -- add any new large AXI-SRAM static to that accounting, or
/// place it in AHB SRAM1/2 instead -- now LINKED as memory.x's `AHB_SRAM`
/// region with an `.ahbram` section, though three prerequisites apply before
/// anything goes there (RCC SRAM1EN/SRAM2EN, zero-init, and this crate's
/// `forbid(unsafe_code)` vs `#[link_section]`): see memory.x and
/// `dap_core::power::peripherals`.
static APP_CELL: StaticCell<Dap> = StaticCell::new();

/// **Compile-time** memory-budget guard — best-practice enforcement (fail the
/// *build*, not just a host test): the board's dominant AXI-SRAM statics (`App`
/// by value + the decoder scratch) plus the `STACK_RESERVE_BYTES` stack reserve
/// must fit the single linked 1 MB AXI-SRAM region. This is the compile-time twin of
/// `dap-arch-tests`' runtime `board_static_footprint_leaves_stack_room_in_linked_axi_sram`
/// guard: with it, a footprint regression that would leave too little stack
/// can't even *link* the firmware. Add any new large AXI-SRAM static to this sum
/// (or place it in the now-linked AHB SRAM1/2 -- see memory.x's prerequisites).
const AXI_SRAM_BYTES: usize = 1024 * 1024;
/// Stack headroom kept clear above the board's statics, in bytes.
///
/// **352 KiB — measured, not assumed**: `tools/mcu-stackprobe/check-tick-qemu.sh`
/// enforces this budget against the whole-firmware-tick worst case (decode-open
/// plus `App::render` in one tick). This was 256 KiB, which was *below* both the
/// isolated decode transient and the whole-tick figure — so the compile-time
/// guard below would have permitted statics that the real stack runs into.
/// Corrected 2026-11-21; keep in lockstep with `check-tick-qemu.sh` and
/// `dap-arch-tests`' `BOARD_STACK_RESERVE`.
///
/// Ratcheted 480 -> 416 -> 352 KiB on 2026-11-22: first by the pin bump to
/// soul-audio-core #111 + #113 (which took the tick 414 -> 308 KiB), then once
/// the probe's compiler was pinned. The intermediate 416 existed because the
/// measurement appeared irreproducible — CI read 308 KiB where a local run read
/// 393 — so it covered the higher figure. That spread turned out to be the
/// rustc version alone (1.95.0 vs 1.100.0, reproducible to the byte once
/// matched), so `tools/mcu-stackprobe/rust-toolchain.toml` now pins it and the
/// reserve can sit against the real number.
///
/// Note which way this cuts — lowering the reserve *frees* 128 KiB of AXI-SRAM
/// for statics, so it loosens the assert below rather than tightening it. That
/// is the intended direction (the placement doc's Phase E wants that room for a
/// framebuffer and DMA rings), but it means this constant must only ever be
/// lowered against a fresh measurement, never to make a static fit.
/// See `docs/plans/2026-11-21-memory-architecture-and-placement.md`.
const STACK_RESERVE_BYTES: usize = 352 * 1024;
const _: () = assert!(
    core::mem::size_of::<Dap>()
        + soul_audio_core::decoder_scratch_len() * core::mem::size_of::<i32>()
        + display::SHARED_FB_BYTES
        + STACK_RESERVE_BYTES
        <= AXI_SRAM_BYTES,
    "board static footprint (App + decoder scratch + display framebuffer) + the 352 KiB stack \
     reserve exceeds the 1 MB AXI-SRAM — shrink a buffer or move a static to AHB SRAM1/2/3",
);
// The assert above counts every AXI-SRAM static that is `size_of`-visible from
// Rust: the `App` (`Dap`), the decoder scratch pool, and the display
// framebuffer (`SHARED_FB`, which the #108 display pipeline added — the earlier
// assert was blind to it). The ONE static it still cannot count is the
// `#[embassy_executor::main]` task POOL — the generated static arena holding the
// main future (its across-await locals), whose size is a compiler-internal fact
// with no `size_of` handle. `cargo xtask memory` reads the real linked `.bss`
// and is therefore the authoritative whole-statics budget gate (CI job
// `mcu-memory-budget`); this compile-time assert is the cheap always-on lower
// bound that fails the *build* on a dominant-static regression.

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    // STM32H7 power supply — MUST match the board's hardware or the core locks out the
    // debugger. The NUCLEO-H7A3ZI-Q is wired "Internal SMPS only" (direct SMPS, LDO
    // bypassed) by default [UM2408 §7.4.8, Table 10, Fig 14 — the "-Q" suffix = SMPS].
    // `PWR_CR3` is write-once per power-on; a config that doesn't match the hardware
    // collapses VCORE a few µs after boot, leaving VDD at 3.3 V but the core dead
    // ("Unable to get core ID") — recoverable only via a BOOT0 ROM-bootloader mass-erase.
    // embassy's default is `SupplyConfig::LDO`, which is WRONG for this board and bricked
    // first silicon exactly this way. ST's rule: direct-SMPS board ⇒ PWR_DIRECT_SMPS_SUPPLY
    // ⇒ embassy `SupplyConfig::DirectSMPS`. See ADR 0016 + docs/hardware/BOARD-H7A3-REFERENCE.md.
    let mut config = embassy_stm32::Config::default();
    config.rcc.supply_config = embassy_stm32::rcc::SupplyConfig::DirectSMPS;
    // SPI3 (storage) kernel clock. The default mux points SPI123 at PLL1_Q, which this
    // firmware doesn't run (it stays on HSI) — so SPI3 init panics "pll1_q not running".
    // Source SPI123 from the always-on CKPER = HSI (64 MHz) instead: no PLL, no overclock,
    // and ample for the 400 kHz SD bring-up. (Move to a PLL source if audio later needs
    // higher SPI throughput.)
    config.rcc.mux.spi123sel = embassy_stm32::rcc::mux::Saisel::PER;
    config.rcc.mux.persel = embassy_stm32::rcc::mux::Persel::HSI;
    // USB (#100): OTG-FS needs a 48 MHz kernel clock. The NUCLEO-H7A3ZI-Q has no
    // HSE, so use the on-chip HSI48 RC (CRS trims it against the USB host SOF) and
    // route the USB clock mux to it. Independent of the SPI3/PER clock above.
    config.rcc.hsi48 = Some(embassy_stm32::rcc::Hsi48Config::new());
    config.rcc.mux.usbsel = embassy_stm32::rcc::mux::Usbsel::HSI48;
    let p = embassy_stm32::init(config);
    obs::info!("board-h7a3: boot");

    // Bring USB up FIRST, before storage — so the board enumerates as "Soul Audio
    // Listener" (#100) even when the SD fails to mount and the board parks below.
    // The MSC bulk endpoints come back here; `msc_task` is spawned once the SD
    // has mounted (below), so the mass-storage drive only appears with media.
    let (msc_in, msc_out) = start_usb(&spawner, p.USB_OTG_HS, p.PA12, p.PA11, p.FLASH);

    // --- E-paper panel bring-up (feature `display-bringup`): drive the SSD1677 on
    // SPI1/CN7 directly, show a test pattern, deep-sleep. Runs first so it works even
    // with no SD card. Consumes SPI1 + PA5/PA7/PA6/PD14/PD15/PB9 (all distinct from
    // the SD's SPI3/PC9-12); blocking SPI, so no DMA channel. ---
    #[cfg(all(feature = "display-bringup", not(feature = "eink-bench")))]
    display_bringup::run(p.SPI1, p.PA5, p.PA7, p.PD14, p.PD15, p.PA6, p.PB9).await;

    // E-ink benchmark runner (feature `eink-bench`): times the refresh modes over RTT,
    // then falls through to the normal boot (SD is a different bus, no conflict).
    #[cfg(feature = "eink-bench")]
    eink_bench::run(p.SPI1, p.PA5, p.PA7, p.PD14, p.PD15, p.PA6, p.PB9).await;

    // Real e-ink panel (normal boot): init the SSD1677 on SPI1/CN7 now. The main loop
    // renders the App's now_playing onto it. A non-responding panel degrades to
    // "no display" (logged) rather than failing the boot — storage is what's required.
    // The driver holds a 16.8 KiB framebuffer by value; keep it OFF the main-task stack
    // (in a StaticCell) so the per-tick render/decode stack has that headroom — a
    // local `epd` on the stack tipped the stack budget and HardFaulted the render.
    #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
    let mut epd: Option<&'static mut display::BoardEpd> =
        match display::build(p.SPI1, p.PA5, p.PA7, p.PD14, p.PD15, p.PA6, p.PB9).await {
            Some(e) => {
                obs::info!("board-h7a3: e-ink panel initialised (SSD1677 on SPI1/CN7)");
                Some(EPD_CELL.init(e))
            }
            None => {
                obs::warn!("board-h7a3: e-ink panel did not respond — running without display");
                None
            }
        };

    // Loading screen: the moment the panel is up — before the slower SD mount + boot
    // doctor below — paint the Soul mark so the user sees the device coming up, not a
    // blank panel. One full refresh; the panel is bistable, so it then holds the image
    // with no power until the boot screens or the app loop redraw over it.
    #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
    if let Some(epd) = epd.as_deref_mut() {
        let mut d = display::BoardDisplay;
        let _ = dap_core::screens::loading::render(&mut d);
        display::present(epd, RefreshAction::Full).await;
        obs::info!("board-h7a3: loading screen shown");
    }

    // --- Storage slice bring-up: probe the PmodMicroSD over SPI3 ---
    // Pins are declared once in the dev-board profile `dap_hw_spec::devboard::SD_SPI3`
    // (ADR 0007: the NUCLEO board has no `.ato`, so its hand-wiring lives in one gated
    // place). The whole bus sits on the black CN8 Zio header (SDMMC row) so every jumper
    // grips: SPI3's alternate SCK/MISO/MOSI = PC10/PC11/PC12 (SDMMC_D2/D3/CK, broken out
    // directly on CN8 with no solder bridge), CS a plain GPIO on PC9. The embassy singletons
    // below MUST match the profile — `the_devboard_pins_the_board_uses_are_declared_in_the_profile`
    // fails the build if they drift. [See docs/hardware/BOARD-H7A3-REFERENCE.md.]
    for dpin in devboard::SD_SPI3 {
        obs::info!(
            "board-h7a3: sd pin {=str} = {=str} ({=str})",
            dpin.signal,
            dpin.pin,
            dpin.header
        );
    }
    // 400 kHz = SD init-safe clock. `new_blocking` arg order is (peri, sck, mosi, miso, config).
    let mut spi_cfg = SpiConfig::default();
    spi_cfg.frequency = Hertz(devboard::SD_SPI_INIT_HZ);
    let spi = Spi::new_blocking(p.SPI3, p.PC10, p.PC12, p.PC11, spi_cfg);
    let cs = Output::new(p.PC9, Level::High, Speed::VeryHigh);
    obs::info!(
        "board-h7a3: SPI3 @ {=u32} Hz init on CN8 (PC10 SCK / PC12 MOSI / PC11 MISO), CS = PC9 — probing microSD",
        devboard::SD_SPI_INIT_HZ
    );

    // Build the real storage port: mount the card, resolve the first track's name, and
    // construct the reused `storage-fat32` SdStorage. Storage is now REQUIRED (the App
    // is generic over `SdStorage`), so a mount/format/empty-card failure is logged and
    // the board parks — there is nothing to play without a card. `mount_sd` and
    // `list_and_pick_first` already log the specific failure before we park.
    let Some(vm) = mount_sd(spi, cs) else {
        obs::error!("board-h7a3: no SD card — storage is required; parking");
        park().await
    };

    // Refresh the on-card identity file before storage takes volume 0
    // (embedded-sdmmc won't open a volume twice). Best-effort; failures are
    // logged, not fatal.
    write_device_json(vm);
    // Brand the drive so "This PC" shows it as "Soul Audio Listener" (via
    // autorun.inf label=), not the raw FAT volume label.
    write_autorun_inf(vm);

    // Now that the SD has mounted, start the USB mass-storage pump (#102): the
    // host sees a removable drive. `msc_task` reads raw blocks through the shared
    // `vm.device()`. Read-only in Phase 1a (so interleaving with the App's FAT
    // reads is corruption-safe); Phase 1b adds writes + the single-owner handoff.
    let msc_blocks = vm.device(|dev| dev.num_blocks()).map(|c| c.0).unwrap_or(0);
    // Publish live status to the vendor control handler (#105) now the card is up.
    {
        use core::sync::atomic::Ordering::Relaxed;
        DEV_SD_PRESENT.store(true, Relaxed);
        DEV_SD_MOUNTED.store(true, Relaxed);
        DEV_BLOCK_COUNT.store(msc_blocks, Relaxed);
        if let Some(free) = sd_free_sectors(vm) {
            DEV_FREE_SECTORS.store(free, Relaxed);
        }
    }
    match msc_task(msc_in, msc_out, vm, msc_blocks) {
        Ok(token) => {
            spawner.spawn(token);
            DEV_MSC_ACTIVE.store(true, core::sync::atomic::Ordering::Relaxed);
        }
        Err(_) => obs::error!("msc: task pool exhausted; mass storage not started"),
    }

    // Dev-only storage benchmark (feature `bench`): TTFB + sustained throughput over RTT,
    // reading the largest file via the shared `&'static` VolumeManager. Run HERE, before
    // `SdStorage::new` holds volume 0 open (embedded-sdmmc won't open a volume twice); the
    // bench opens/reads/closes its own. The SPI is already at the active clock (mount_sd
    // re-clocked and verified it), disclosed to the bench via ACTIVE_SD_HZ.
    #[cfg(feature = "bench")]
    bench::run(vm, ACTIVE_SD_HZ.load(core::sync::atomic::Ordering::Relaxed));

    let Some(names) = list_and_pick_first(vm) else {
        obs::error!("board-h7a3: no readable files on card — parking");
        park().await
    };
    let storage = match SdStorage::new(vm, VolumeIdx(0), names) {
        Ok(s) => s,
        Err(e) => {
            obs::error!("sd: SdStorage::new failed: {}", defmt::Debug2Format(&e));
            park().await
        }
    };

    // Open the card-baked `.soulidx` catalog NOW, while `storage` is still ours (the
    // `&self` borrow ends here, before `storage` moves into the App below). An
    // un-baked card has no `.soulidx` → `Err`, handled with a fixture fallback later.
    let index_source = storage.open_index_source();

    // Controls input (the real GPIO `Controls` port, replacing `StubControls`): the
    // HW-040 rotary encoder on TIM3 quadrature mode (A = PC6/CH1, B = PC7/CH2) with
    // its active-low switch on PB15, plus the active-HIGH on-board B1 on PC13. All
    // pins are declared in `dap_hw_spec::devboard::CONTROLS` (ADR 0007 drift gate).
    // Rotate moves the list selection; a press advances / a long press toggles the
    // header toolbar (`App::map_input`). Internal pull-ups on the encoder A/B are
    // robust whether or not the HW-040 board carries its own; the switch (active-low)
    // and B1 (active-high) pulls match their polarity.
    for dpin in devboard::CONTROLS {
        obs::info!(
            "board-h7a3: controls pin {=str} = {=str} ({=str})",
            dpin.signal,
            dpin.pin,
            dpin.header
        );
    }
    let qei_cfg = QeiConfig {
        ch1_pull: Pull::Up,
        ch2_pull: Pull::Up,
        mode: QeiMode::Mode3, // x4 counting (both edges of both channels)
        auto_reload: u16::MAX,
    };
    let qei = Qei::new(p.TIM3, p.PC6, p.PC7, qei_cfg);
    let board_controls = controls::BoardControls::new(
        qei,
        Input::new(p.PB15, Pull::Up),   // encoder switch, active-low
        Input::new(p.PC13, Pull::Down), // on-board B1, active-high
    );

    // `init_with` (not `init`) so the large `App` is constructed in-place inside
    // `APP_CELL`'s storage rather than built on `main`'s stack and moved — the
    // documented `StaticCell` guidance for big `T` ("If T is big, [init] is likely
    // to cause stack overflows. Consider init_with instead"). The real `SdStorage`
    // (small, holds a `&'static VolumeManager`) is moved into the closure.
    let app: &'static mut Dap = APP_CELL.init_with(move || {
        App::new(
            StubSink,
            storage,
            StubPower,
            board_controls,
            make_display(),
            AppConfig::default(),
            board_scratch,
        )
    });
    obs::info!("board-h7a3: App constructed (real SD storage + stub audio/power/controls/display)");

    // Boot doctor: run every unit health check + the storage->decode integration check
    // and log the one-glance summary. This replaces the old ad-hoc storage probe —
    // `run_doctor` exercises the same SPI -> FAT32 -> SdSource path, now structured.
    let health = app.run_doctor();
    obs::info!(
        "board-h7a3: boot doctor worst={=u8} (0=ok,1=degraded,2=failed)",
        health.worst().rank()
    );

    // Healthcheck UX: if the doctor found trouble, surface it on the panel with a
    // diagnostic code the user can quote to support (the Soul Audio Player app reads
    // the full SD report — a follow-up once the storage port grows a write path).
    // `diagnostic_code` is `None` when everything is Ok, so a healthy boot skips this
    // entirely. We hold the screen briefly, then continue in best-effort mode rather
    // than bricking — a failed check can still leave the device partly usable, and the
    // user already has the code on screen.
    #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
    if let Some(code) = health.diagnostic_code() {
        obs::warn!("board-h7a3: boot health {}", code.as_str());
        if let Some(epd) = epd.as_deref_mut() {
            let mut d = display::BoardDisplay;
            let view = dap_core::screens::health::HealthView {
                code: code.as_str(),
                failed: health.worst().rank() >= 2,
            };
            let _ = dap_core::screens::health::render(&mut d, &view);
            display::present(epd, RefreshAction::Full).await;
            Timer::after(Duration::from_secs(4)).await;
        }
    }

    // Queue track 0 against the real SD storage. `open(0)` now succeeds (the card has
    // files), so the engine's poll_open/open/provide chain runs for real each tick; if
    // track 0 is not a decodable audio file the decode errors and `App::tick` swallows
    // it into `TickOutcome::pump` — the transport still ticks. The boot doctor above
    // already confirmed the storage->decode handoff.
    app.set_queue(1, 0);
    obs::info!("board-h7a3: queue armed");

    let mut last_render_ms: Option<u64> = None;
    let mut now_ms: u64 = 0;
    const PERIOD_MS: u64 = 20;

    // The music library the UI reads: the real SD-baked `.soulidx` catalog if the
    // card is baked, else a built-in fixture so an un-baked card still shows a
    // browsable list rather than a blank panel.
    let fixture = dap_core::library::FixtureLibrary;
    let sd_library: Option<&'static DapLibrary> = match index_source {
        Ok(src) => {
            obs::info!("board-h7a3: .soulidx catalog opened — browsing the SD library");
            let lib: &'static DapLibrary =
                LIBRARY_CELL.init(dap_core::sd_library::SdLibrary::new(src));
            Some(lib)
        }
        Err(e) => {
            obs::warn!(
                "board-h7a3: no .soulidx catalog ({}) — browsing the built-in fixture library",
                defmt::Debug2Format(&e)
            );
            None
        }
    };
    let library: &dyn dap_core::library::Library = match sd_library {
        Some(lib) => lib,
        None => &fixture,
    };

    // Land on the Albums list so the panel opens straight into the routed library
    // browse view (the clearest on-device proof of the data path) rather than the
    // empty now-playing screen.
    app.set_screen(dap_core::nav::Screen::Albums);

    loop {
        // The one run-loop step this board and `dap-sim`'s
        // `tests/firmware_step.rs` both call -- see `dap_core::firmware`'s
        // module docs ("test what you ship").
        let outcome = firmware::step(app, now_ms, &mut last_render_ms, library);

        if outcome.tick.play_pause_toggled {
            obs::info!("board-h7a3: play/pause toggled");
        }
        if outcome.tick.track_advanced {
            obs::info!("board-h7a3: track advanced");
        }
        if outcome.tick.low_battery {
            obs::info!("board-h7a3: low battery");
        }
        if outcome.tick.critical_shutdown {
            obs::info!("board-h7a3: critical shutdown");
        }
        // The refresh policy (dap_core::display::refresh) decides whether a
        // redrawn frame is worth committing to the panel at all, so log which of
        // the three outcomes happened rather than just "refreshed" — on real
        // hardware the distinction is a 3 s full flash vs a 300 ms partial vs
        // nothing.
        match outcome.render {
            Some(Ok(RefreshAction::Full)) => obs::info!("board-h7a3: display full refresh"),
            Some(Ok(RefreshAction::Partial(_))) => {
                obs::info!("board-h7a3: display partial refresh")
            }
            Some(Ok(RefreshAction::None)) => {
                obs::info!("board-h7a3: frame redrawn, panel unchanged")
            }
            Some(Err(_)) => obs::info!("board-h7a3: display refresh failed"),
            None => {}
        }

        // Commit the rendered frame to the real panel (normal build). `firmware::step`
        // already drew now_playing into `BoardDisplay`'s shared framebuffer and chose
        // the RefreshAction; `present` blits it into the driver and runs the waveform.
        #[cfg(all(not(feature = "display-bringup"), not(feature = "eink-bench")))]
        if let (Some(epd), Some(Ok(action))) = (epd.as_deref_mut(), outcome.render) {
            display::present(epd, action).await;
        }

        if now_ms.is_multiple_of(5_000) {
            obs::info!(
                "board-h7a3: heartbeat t={=u64}ms volume={=f32} soc_permille={=u16}",
                now_ms,
                app.volume(),
                app.power_soc()
            );
        }

        now_ms = now_ms.saturating_add(PERIOD_MS);
        Timer::after(Duration::from_millis(PERIOD_MS)).await;
    }
}
