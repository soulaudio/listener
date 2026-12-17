//! `cargo xtask memory` — static memory profiler + budget gate for the firmware.
//!
//! Best-in-industry embedded memory management is layered: cheap always-on compile-time
//! guards, static footprint/stack analysis, then measured high-water (hardware/QEMU).
//! This tool is the **host-side, no-hardware** layer an agent or dev runs for a single
//! reproducible report + pass/fail gate:
//!
//! - Builds the board firmware (`--features hardware`) and reads the linked ELF.
//! - Section sizes (`llvm-size`) + the biggest statics (`llvm-nm`) — the real `.bss`.
//! - A RAM budget **ledger** vs the 1 MB AXI-SRAM: every static (NOT just App+scratch —
//!   the compile-time assert's blind spot that let the display framebuffers shrink the
//!   stack unnoticed) plus the measured stack reserve.
//! - `--frames` (nightly): per-function stack frames via `-Zemit-stack-sizes` +
//!   `llvm-readobj --stack-sizes` — shows *where* the stack goes (the decoders).
//!
//! It never flashes and never needs QEMU; the dynamic high-water probe
//! (`tools/mcu-stackprobe`, QEMU) is the complementary measured layer.

mod parse;
mod report;

use anyhow::{bail, Context, Result};
use std::path::PathBuf;
use std::process::Command;

/// STM32H7A3 AXI-SRAM: the single linked RAM region `.bss` + stack share (memory.x).
pub const AXI_SRAM_BYTES: u64 = 1024 * 1024;
/// Measured whole-tick stack reserve kept clear above the statics (kept in lockstep with
/// `board-h7a3`'s `STACK_RESERVE_BYTES` + the mcu-stackprobe `DYNAMIC_TICK_BUDGET_KIB`).
pub const STACK_RESERVE_BYTES: u64 = 352 * 1024;

pub struct MemoryArgs {
    /// Also emit the per-function stack-frame table (needs a nightly `-Zemit-stack-sizes`
    /// rebuild — slower, but shows the stack hogs).
    pub frames: bool,
}

/// Locate an `llvm-*` tool shipped with the toolchain (llvm-tools component).
fn llvm_tool(name: &str) -> Result<PathBuf> {
    let sysroot = String::from_utf8(
        Command::new("rustc")
            .args(["--print", "sysroot"])
            .output()
            .context("running rustc --print sysroot")?
            .stdout,
    )?;
    let sysroot = sysroot.trim();
    // rustlib/<host>/bin/<tool>[.exe]
    let host = String::from_utf8(Command::new("rustc").arg("-vV").output()?.stdout)?
        .lines()
        .find_map(|l| l.strip_prefix("host: ").map(str::to_string))
        .context("no host triple from rustc -vV")?;
    for ext in ["", ".exe"] {
        let p = PathBuf::from(format!("{sysroot}/lib/rustlib/{host}/bin/{name}{ext}"));
        if p.exists() {
            return Ok(p);
        }
    }
    bail!("{name} not found in the toolchain; run `rustup component add llvm-tools`")
}

/// Build the board firmware (release, hardware) and return the ELF path.
fn build_board(stack_sizes: bool) -> Result<PathBuf> {
    let mut cmd = Command::new("cargo");
    if stack_sizes {
        cmd.arg("+nightly");
    }
    cmd.args([
        "build",
        "--release",
        "-p",
        "board-h7a3",
        "--target",
        "thumbv7em-none-eabihf",
        "--features",
        "hardware",
    ])
    .current_dir("dap");
    // ALWAYS set RUSTFLAGS explicitly, for both the plain and the `--frames` build.
    //
    // `RUSTFLAGS` *overrides* (does not merge with) the `target.rustflags` in the
    // root `.cargo/config.toml` — so the two linker args the board needs (`-Tlink.x`,
    // `-Tdefmt.x`) must be re-supplied here. Doing it unconditionally makes the gate
    // immune to an ambient `RUSTFLAGS` in the caller's environment: CI sets
    // `RUSTFLAGS: -D warnings` workspace-wide (ci-firmware.yml), which would otherwise
    // clobber the config's link args and fail the board link with "MEMORY.RAM not
    // found" / cannot find linker script. The `linker = "flip-link"` setting comes
    // from config (not rustflags), so it is unaffected and the board still links with
    // flip-link exactly as the flashed firmware does.
    let mut flags = String::from("-C link-arg=-Tlink.x -C link-arg=-Tdefmt.x");
    if stack_sizes {
        flags.push_str(" -Z emit-stack-sizes");
    }
    cmd.env("RUSTFLAGS", flags);
    let st = cmd.status().context("building board firmware")?;
    if !st.success() {
        bail!("board firmware build failed");
    }
    Ok(PathBuf::from(
        "dap/target/thumbv7em-none-eabihf/release/board-h7a3",
    ))
}

pub fn run(args: MemoryArgs) -> Result<()> {
    let elf = build_board(args.frames)?;
    let elf_s = elf.to_string_lossy().to_string();

    // Sections (llvm-size -A -d).
    let size = llvm_tool("llvm-size")?;
    let size_out = Command::new(&size)
        .args(["-A", "-d", &elf_s])
        .output()
        .context("running llvm-size")?;
    let sections = parse::sections(&String::from_utf8_lossy(&size_out.stdout));

    // Biggest statics (llvm-nm --print-size --size-sort --radix=d).
    let nm = llvm_tool("llvm-nm")?;
    let nm_out = Command::new(&nm)
        .args(["--print-size", "--size-sort", "--radix=d", &elf_s])
        .output()
        .context("running llvm-nm")?;
    let statics = parse::statics(&String::from_utf8_lossy(&nm_out.stdout));

    // Optional per-function stack frames (nightly emit-stack-sizes).
    let frames = if args.frames {
        let readobj = llvm_tool("llvm-readobj")?;
        let out = Command::new(&readobj)
            .args(["--stack-sizes", "--elf-output-style=JSON", &elf_s])
            .output()
            .context("running llvm-readobj --stack-sizes")?;
        parse::stack_frames(&String::from_utf8_lossy(&out.stdout))
    } else {
        Vec::new()
    };

    let pass = report::emit(&sections, &statics, &frames);
    if !pass {
        bail!("memory budget gate FAILED (see ledger above)");
    }
    Ok(())
}
