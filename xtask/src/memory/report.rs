//! Render the memory report + the corrected budget gate (host, std).

use super::parse::Static;
use super::{AXI_SRAM_BYTES, STACK_RESERVE_BYTES};

#[allow(clippy::cast_precision_loss)]
fn kib(b: u64) -> String {
    format!("{:.1} KiB", b as f64 / 1024.0)
}

/// Measured whole-tick stack high-water (QEMU, `tools/mcu-stackprobe` check-tick-qemu.sh).
/// Decode dominates; the display render is negligible (confirmed by `--frames`). This is
/// the reference the available stack must clear with margin.
const MEASURED_TICK_PEAK_BYTES: u64 = 308 * 1024;

pub fn emit(sections: &[(String, u64)], statics: &[Static], frames: &[(String, u64)]) -> bool {
    let get = |n: &str| {
        sections
            .iter()
            .find(|(name, _)| name == n)
            .map_or(0, |(_, s)| *s)
    };
    let (bss, data, uninit, ahbram) = (get(".bss"), get(".data"), get(".uninit"), get(".ahbram"));
    let (text, rodata, vtable) = (get(".text"), get(".rodata"), get(".vector_table"));

    let ram_statics = bss + data + uninit; // AXI-SRAM statics
    let flash = text + rodata + vtable + data; // .data is loaded from FLASH
    let avail_stack = AXI_SRAM_BYTES.saturating_sub(ram_statics);
    let used = ram_statics + STACK_RESERVE_BYTES;

    println!("\n# Memory report — board-h7a3 (STM32H7A3: 1 MiB AXI-SRAM, 2 MiB FLASH)\n");

    println!("## Sections");
    println!(
        "  FLASH used : {:>10}   (.text {} + .rodata {} + vtable {})",
        kib(flash),
        kib(text),
        kib(rodata),
        kib(vtable)
    );
    println!(
        "  AXI statics: {:>10}   (.bss {} + .data {} + .uninit {})",
        kib(ram_statics),
        kib(bss),
        kib(data),
        kib(uninit)
    );
    println!(
        "  AHB-SRAM   : {:>10}   (128 KiB region at 0x30000000)",
        kib(ahbram)
    );

    println!("\n## RAM budget ledger (1 MiB AXI-SRAM)");
    println!(
        "  ALL statics (real .bss+.data+.uninit)   : {}",
        kib(ram_statics)
    );
    println!(
        "  stack reserve (measured tick + margin)  : {}",
        kib(STACK_RESERVE_BYTES)
    );
    println!(
        "  statics + reserve                       : {} / {}  (slack {})",
        kib(used),
        kib(AXI_SRAM_BYTES),
        kib(AXI_SRAM_BYTES.saturating_sub(used))
    );
    println!(
        "  available stack (AXI − statics)         : {}",
        kib(avail_stack)
    );
    println!(
        "  measured whole-tick peak (QEMU ref)     : {}  → {} headroom over it",
        kib(MEASURED_TICK_PEAK_BYTES),
        kib(avail_stack.saturating_sub(MEASURED_TICK_PEAK_BYTES))
    );
    // What the board's compile-time assert (main.rs) counts — summed from the REAL linked
    // statics (not hardcoded, so it tracks App/scratch/framebuffer size changes): the App
    // (`APP_CELL`) + the decoder scratch pool (`SCRATCH`) + the display framebuffer
    // (`SHARED_FB`). Its one blind spot is the embassy `#[main]` task POOL — no compile-time
    // `size_of` handle — which is exactly what reading the real `.bss` here covers.
    let assert_counts: u64 = statics
        .iter()
        .filter(|s| {
            s.name.contains("APP_CELL")
                || s.name.contains("SCRATCH")
                || s.name.contains("SHARED_FB")
        })
        .map(|s| s.size)
        .sum();
    println!(
        "  board compile-time assert counts        : {}  (misses {} of real statics — the embassy #[main] task POOL)",
        kib(assert_counts),
        kib(ram_statics.saturating_sub(assert_counts))
    );

    println!("\n## Top statics (.bss/.data)");
    for s in statics.iter().take(10) {
        println!("  {:>10}  [{}]  {}", kib(s.size), s.kind, s.name);
    }

    if frames.is_empty() {
        println!(
            "\n(run with `--frames` for the per-function stack-frame table — the decode path)"
        );
    } else {
        println!("\n## Top stack frames (per-function OWN frame; sum != peak — decode dominates)");
        for (n, s) in frames.iter().take(12) {
            println!("  {:>10}  {}", kib(*s), n);
        }
    }

    // The honest gate: ALL statics + the reserve must fit the AXI-SRAM — unlike the
    // board's compile-time assert, which counts only App + scratch.
    let pass = used <= AXI_SRAM_BYTES && avail_stack > MEASURED_TICK_PEAK_BYTES;
    println!();
    if pass {
        println!(
            "GATE: OK — all statics + {} reserve fit; available stack {} clears the measured peak.",
            kib(STACK_RESERVE_BYTES),
            kib(avail_stack)
        );
        if ahbram == 0 {
            println!(
                "HINT: 128 KiB AHB-SRAM is unused — relocating SHARED_FB (16.4 KiB) there frees AXI stack."
            );
        }
    } else {
        println!(
            "GATE: FAIL — statics ({}) leave only {} stack, which does not clear the {} measured peak with margin.",
            kib(ram_statics),
            kib(avail_stack),
            kib(MEASURED_TICK_PEAK_BYTES)
        );
    }
    pass
}
