//! ADR 0017: the `obs` facade is the only logging in firmware crates. Raw defmt,
//! `log`, and `print*!` are banned outside `dap-core/src/obs.rs`. Text-only.

use dap_arch_tests::adr;
use std::path::{Path, PathBuf};

/// Firmware crate `src` roots that must log only through `obs`.
const FIRMWARE_SRC_DIRS: &[&str] = &[
    "core/src",
    "storage-fat32/src",
    "board-h7a3/src",
    // The real SSD1677 e-ink display driver (Phase E). No logging yet, but it is a
    // firmware adapter that lands in the board, so the facade rule covers it now —
    // before its logging is written.
    "eink-ssd1677/src",
];

/// Banned substrings (logging that is not the `obs` facade). `defmt::Debug2Format` /
/// `defmt::Display2Format` are TYPES (formatting adapters), not logging — not banned.
const BANNED: &[&str] = &[
    "use defmt::",
    "defmt::info!",
    "defmt::warn!",
    "defmt::error!",
    "defmt::debug!",
    "defmt::trace!",
    "defmt::println!",
    "log::info!",
    "log::warn!",
    "log::error!",
    "log::debug!",
    "log::trace!",
    "println!",
    "eprintln!",
    "eprint!",
    "print!",
];

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|_| panic!("read_dir {dir:?}")) {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn the_firmware_logs_only_through_obs() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for d in FIRMWARE_SRC_DIRS {
        collect_rs(&base.join(d), &mut files);
    }
    assert!(
        !files.is_empty(),
        "scanned no firmware sources — path wrong?"
    );

    for path in files {
        // The facade itself is the one sanctioned place defmt is named.
        if path.file_name().and_then(|n| n.to_str()) == Some("obs.rs") {
            continue;
        }
        // Strip full-line comments so a doc comment or prose that mentions a banned
        // form (e.g. the word `println!` in a sentence) cannot spuriously fail the
        // build — same approach as firmware_layering's `code_only`.
        let raw = std::fs::read_to_string(&path).expect("readable");
        let src: String = raw
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        for pat in BANNED {
            assert!(
                !src.contains(pat),
                "{} logs outside the obs facade — found `{}`. Route it through \
                 dap_core::obs::{{info,warn,error}}!. {}",
                path.display(),
                pat,
                adr::LOG_ONLY.see()
            );
        }
    }
}
