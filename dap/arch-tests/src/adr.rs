//! The single source of truth for ADR paths. Every architecture test links its
//! ADR through a const here — no test writes a `docs/adr/…` literal of its own.
//! `dap-arch-tests` is host/std, so `String`/`format!` are available.
//!
//! Kept in 1:1 agreement with `docs/adr/*.md`, the `docs/adr/README.md` index,
//! and the shell sidecar `tools/adr-paths.sh` by
//! `tests/adr_registry.rs::every_adr_is_registered`.

/// One architecture decision record: its number, file slug, and title.
pub struct Adr {
    pub id: &'static str,
    pub slug: &'static str,
    pub title: &'static str,
}

impl Adr {
    /// Repo-root-relative path. Built from the constant — never written by hand.
    pub fn path(&self) -> String {
        format!("docs/adr/{}-{}.md", self.id, self.slug)
    }

    /// The text every failing architecture test ends with.
    pub fn see(&self) -> String {
        format!("See ADR {}: {}", self.id, self.path())
    }
}

pub const HEXAGONAL_PORTS: Adr = Adr {
    id: "0001",
    slug: "hexagonal-ports-and-adapters",
    title: "Hexagonal ports & adapters; dap-core names no pin or peripheral",
};
pub const SLICES_DONT_CROSS_IMPORT: Adr = Adr {
    id: "0002",
    slug: "vertical-slices-dont-cross-import",
    title: "Vertical feature slices never import each other",
};
pub const NO_UNSAFE: Adr = Adr {
    id: "0003",
    slug: "no-unsafe-on-the-embedded-path",
    title: "No unsafe on the embedded path",
};
pub const NO_HEAP_AUDIO: Adr = Adr {
    id: "0004",
    slug: "no-heap-on-the-audio-path",
    title: "No heap on the audio path",
};
pub const STATIC_SRAM_BUDGETS: Adr = Adr {
    id: "0005",
    slug: "static-axi-sram-budgets",
    title: "Static AXI-SRAM memory budgets",
};
pub const MEASURED_STACK: Adr = Adr {
    id: "0006",
    slug: "stack-headroom-is-measured",
    title: "Stack headroom is measured in QEMU, not reasoned",
};
pub const PINS_ONE_SOURCE: Adr = Adr {
    id: "0007",
    slug: "pins-have-one-generated-source",
    title: "Pins have one generated source of truth, committed and reviewed",
};
pub const CORE_IS_PINNED: Adr = Adr {
    id: "0008",
    slug: "soul-audio-core-is-pinned",
    title: "soul-audio-core is pinned for reproducible builds",
};
pub const BANNED_DEPS: Adr = Adr {
    id: "0009",
    slug: "banned-dependencies",
    title: "Banned dependencies (epd-waveshare, minimp3)",
};
pub const ONE_RUN_LOOP: Adr = Adr {
    id: "0010",
    slug: "one-firmware-step-run-loop",
    title: "One firmware::step run-loop the board and sim both drive",
};
pub const GAPLESS_ONE_DECODER: Adr = Adr {
    id: "0011",
    slug: "one-resident-decoder-gapless",
    title: "One resident decoder; gapless via the output ring",
};
pub const TARGET_IS_H7A3: Adr = Adr {
    id: "0012",
    slug: "firmware-target-is-h7a3",
    title: "Firmware targets STM32H7A3; production PCB modeled on H743",
};
pub const NO_AAC: Adr = Adr {
    id: "0013",
    slug: "aac-is-not-decodable",
    title: "AAC/HE-AAC deliberately not decodable (patent/licensing)",
};
pub const HARDWARE_SLICE_RULES: Adr = Adr {
    id: "0014",
    slug: "hardware-slice-rules",
    title: "Hardware slice rules: main.ato sole namer; every module has a check build",
};
pub const ZERO_INIT_RAM: Adr = Adr {
    id: "0015",
    slug: "zero-init-ram-for-ecc",
    title: "Firmware zero-inits RAM at boot for STM32H7 ECC",
};
pub const SMPS_SUPPLY: Adr = Adr {
    id: "0016",
    slug: "h7-smps-power-supply",
    title: "Firmware sets DirectSMPS to match the NUCLEO-H7A3ZI-Q power hardware",
};
pub const LOG_ONLY: Adr = Adr {
    id: "0017",
    slug: "structured-logging-only",
    title: "The obs facade is the only logging in firmware crates",
};
pub const SLICE_HEALTH: Adr = Adr {
    id: "0018",
    slug: "every-slice-has-a-health-check",
    title: "Every slice adapter implements HealthCheck; the doctor runs integration checks",
};
pub const USB_IDENTITY: Adr = Adr {
    id: "0019",
    slug: "usb-vendor-product-identity",
    title: "USB vendor/product identity (pid.codes 0x1209; Test PID is prototype-only)",
};
pub const FIRMWARE_UPDATE_EMBASSY_BOOT: Adr = Adr {
    id: "0020",
    slug: "firmware-update-via-embassy-boot",
    title: "Over-USB firmware update via embassy-boot A/B; the bootloader is the lone unsafe crate",
};

pub const COMMIT_CONVENTION: Adr = Adr {
    id: "0021",
    slug: "commits-and-pr-titles-follow-the-shared-convention",
    title: "Commits and PR titles follow the shared convention",
};
pub const AGENT_CONFIG: Adr = Adr {
    id: "0022",
    slug: "agent-config-lives-in-the-repo",
    title: "Agent config lives in the repo",
};
pub const SIZE_AND_TOOLCHAIN: Adr = Adr {
    id: "0023",
    slug: "size-limits-and-the-toolchain-pin-are-gates",
    title: "Size limits and the toolchain pin are gates",
};

/// Every registered ADR. `every_adr_is_registered` holds this in 1:1 agreement
/// with the `docs/adr/` corpus, the README index, and `tools/adr-paths.sh`.
pub const ALL: &[&Adr] = &[
    &HEXAGONAL_PORTS,
    &SLICES_DONT_CROSS_IMPORT,
    &NO_UNSAFE,
    &NO_HEAP_AUDIO,
    &STATIC_SRAM_BUDGETS,
    &MEASURED_STACK,
    &PINS_ONE_SOURCE,
    &CORE_IS_PINNED,
    &BANNED_DEPS,
    &ONE_RUN_LOOP,
    &GAPLESS_ONE_DECODER,
    &TARGET_IS_H7A3,
    &NO_AAC,
    &HARDWARE_SLICE_RULES,
    &ZERO_INIT_RAM,
    &SMPS_SUPPLY,
    &LOG_ONLY,
    &SLICE_HEALTH,
    &USB_IDENTITY,
    &FIRMWARE_UPDATE_EMBASSY_BOOT,
    &COMMIT_CONVENTION,
    &AGENT_CONFIG,
    &SIZE_AND_TOOLCHAIN,
];
