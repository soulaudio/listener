# ADR system + arch-test linkage — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the listener repo a `docs/adr/` corpus whose every rule is linked to its enforcing test through one ADR-path constants file, and wire the gate into lefthook + CI.

**Architecture:** Mirror `soul-player-ng`'s `docs/adr/` doc convention; add `dap/arch-tests/src/adr.rs` as the single source of ADR paths (`Adr{id,slug,title}` + consts + `ALL`); a text-only registry test keeps the corpus, the table, the README index, and a shell sidecar in 1:1 agreement; existing fitness-function tests gain an `Enforced by` ADR line and an `adr::X.see()` suffix on their failure message.

**Tech Stack:** Rust (host/std test crate `dap-arch-tests`), POSIX shell (`tools/*.sh`), lefthook, GitHub Actions.

## Global Constraints

- Conventional Commits; commit-msg policy hook enforces it. No AI/attribution trailers.
- AGPL-3.0; `#![forbid(unsafe_code)]` on embedded crates (not `dap-arch-tests`, which is host/std).
- `cargo fmt` is law; `clippy -D warnings`. `Cargo.lock` committed.
- Arch tests must run **without** the embedded toolchain or network (text/`cargo metadata` only), skipping rather than failing when a tool is absent — mirror `dap/arch-tests/tests/hardware_slices.rs`.
- Repo-root-relative ADR paths only; **no `docs/adr/…` literal may appear in any `.rs` under `dap/` except `adr.rs`** (acceptance criterion 2 of the spec).
- Spec: `docs/plans/2026-12-14-adr-system-and-arch-test-linkage.md`.

---

### Task 1: ADR constants module (the single source)

**Files:**
- Create: `dap/arch-tests/src/adr.rs`
- Modify: `dap/arch-tests/src/lib.rs` (add `pub mod adr;`)
- Test: `dap/arch-tests/tests/adr_registry.rs` (created here, extended in Task 3)

**Interfaces:**
- Produces: `dap_arch_tests::adr::{Adr, ALL}` and one `pub const` per ADR (e.g. `adr::HEXAGONAL_PORTS`); `Adr::path(&self) -> String`, `Adr::see(&self) -> String`.

- [ ] **Step 1: Write the failing test** — `dap/arch-tests/tests/adr_registry.rs`:

```rust
use dap_arch_tests::adr;

#[test]
fn adr_constants_are_well_formed() {
    assert!(!adr::ALL.is_empty(), "no ADRs registered");
    let mut ids = std::collections::BTreeSet::new();
    let mut slugs = std::collections::BTreeSet::new();
    for a in adr::ALL {
        assert_eq!(a.id.len(), 4, "ADR id must be 4 digits: {:?}", a.id);
        assert!(a.id.chars().all(|c| c.is_ascii_digit()), "ADR id not numeric: {:?}", a.id);
        assert!(ids.insert(a.id), "duplicate ADR id {}", a.id);
        assert!(slugs.insert(a.slug), "duplicate ADR slug {}", a.slug);
        assert_eq!(a.path(), format!("docs/adr/{}-{}.md", a.id, a.slug));
        assert!(a.see().contains(a.id) && a.see().contains("docs/adr/"), "see() must name id + path");
    }
}
```

- [ ] **Step 2: Run to verify it fails** — `cd dap && cargo test -p dap-arch-tests --test adr_registry` → FAIL (`adr` module missing).

- [ ] **Step 3: Implement `src/adr.rs`** (the full bootstrap set from the spec table):

```rust
//! The single source of truth for ADR paths. Every architecture test links its
//! ADR through a const here — no test writes a `docs/adr/…` literal of its own.
//! `dap-arch-tests` is host/std, so `String`/`format!` are available.
//! Kept in 1:1 agreement with `docs/adr/*.md` and the README index by
//! `tests/adr_registry.rs::every_adr_is_registered`.

pub struct Adr { pub id: &'static str, pub slug: &'static str, pub title: &'static str }

impl Adr {
    pub fn path(&self) -> String { format!("docs/adr/{}-{}.md", self.id, self.slug) }
    pub fn see(&self) -> String { format!("See ADR {}: {}", self.id, self.path()) }
}

pub const HEXAGONAL_PORTS: Adr = Adr { id: "0001", slug: "hexagonal-ports-and-adapters", title: "Hexagonal ports & adapters; dap-core names no pin or peripheral" };
pub const SLICES_DONT_CROSS_IMPORT: Adr = Adr { id: "0002", slug: "vertical-slices-dont-cross-import", title: "Vertical feature slices never import each other" };
pub const NO_UNSAFE: Adr = Adr { id: "0003", slug: "no-unsafe-on-the-embedded-path", title: "No unsafe on the embedded path" };
pub const NO_HEAP_AUDIO: Adr = Adr { id: "0004", slug: "no-heap-on-the-audio-path", title: "No heap on the audio path" };
pub const STATIC_SRAM_BUDGETS: Adr = Adr { id: "0005", slug: "static-axi-sram-budgets", title: "Static AXI-SRAM memory budgets" };
pub const MEASURED_STACK: Adr = Adr { id: "0006", slug: "stack-headroom-is-measured", title: "Stack headroom is measured in QEMU, not reasoned" };
pub const PINS_ONE_SOURCE: Adr = Adr { id: "0007", slug: "pins-have-one-generated-source", title: "Pins have one generated source of truth, committed and reviewed" };
pub const CORE_IS_PINNED: Adr = Adr { id: "0008", slug: "soul-audio-core-is-pinned", title: "soul-audio-core is pinned for reproducible builds" };
pub const BANNED_DEPS: Adr = Adr { id: "0009", slug: "banned-dependencies", title: "Banned dependencies (epd-waveshare, minimp3)" };
pub const ONE_RUN_LOOP: Adr = Adr { id: "0010", slug: "one-firmware-step-run-loop", title: "One firmware::step run-loop the board and sim both drive" };
pub const GAPLESS_ONE_DECODER: Adr = Adr { id: "0011", slug: "one-resident-decoder-gapless", title: "One resident decoder, PRELOAD=0, gapless via the output ring" };
pub const TARGET_IS_H7A3: Adr = Adr { id: "0012", slug: "firmware-target-is-h7a3", title: "Firmware targets STM32H7A3; production PCB modeled on H743" };
pub const NO_AAC: Adr = Adr { id: "0013", slug: "aac-is-not-decodable", title: "AAC/HE-AAC deliberately not decodable (patent/licensing)" };
pub const HARDWARE_SLICE_RULES: Adr = Adr { id: "0014", slug: "hardware-slice-rules", title: "Hardware slice rules: main.ato sole namer; every module has a check build" };

pub const ALL: &[&Adr] = &[
    &HEXAGONAL_PORTS, &SLICES_DONT_CROSS_IMPORT, &NO_UNSAFE, &NO_HEAP_AUDIO,
    &STATIC_SRAM_BUDGETS, &MEASURED_STACK, &PINS_ONE_SOURCE, &CORE_IS_PINNED,
    &BANNED_DEPS, &ONE_RUN_LOOP, &GAPLESS_ONE_DECODER, &TARGET_IS_H7A3,
    &NO_AAC, &HARDWARE_SLICE_RULES,
];
```

Add to `dap/arch-tests/src/lib.rs`: `pub mod adr;`

- [ ] **Step 4: Run to verify it passes** — `cd dap && cargo test -p dap-arch-tests --test adr_registry` → PASS.

- [ ] **Step 5: Commit** — `git add dap/arch-tests/src/adr.rs dap/arch-tests/src/lib.rs dap/arch-tests/tests/adr_registry.rs && git commit -m "feat(arch): add the ADR-path constants module"`

---

### Task 2: ADR corpus (`docs/adr/`)

**Files:**
- Create: `docs/adr/README.md` and `docs/adr/0001-…md` … `0014-…md` (slugs exactly match `adr::ALL`).

**Interfaces:**
- Consumes: `adr::ALL` (id/slug/title per file); `ARCHITECTURE.md §12` and the spec table for each decision's Context/Decision/Consequences and `Enforced by`.

- [ ] **Step 1: Write `docs/adr/README.md`** — copy the player-ng structure: intro, the two governing rules, a **Format** fenced block (the ADR template), an **Index** table with a row per ADR (`[NNNN](file) | title | enforcing test`), and the "policy guards are not ADRs" note.

- [ ] **Step 2: Author each ADR** using this template, one file per `adr::ALL` entry, slug identical to the const:

```
# ADR NNNN: <title from adr::ALL>

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: <exact test fn + file from the spec table; or `convention` for 0011>

## Context
<2–4 sentences, sourced from ARCHITECTURE.md's matching §>

## Decision
<the rule, stated so compliance is distinguishable from violation>

## Consequences
<trade-offs, the sanctioned escape hatch, and the enforcing gate>
```

Worked example — `docs/adr/0003-no-unsafe-on-the-embedded-path.md`:

```
# ADR 0003: No unsafe on the embedded path

- Status: Accepted
- Date: 2026-12-14 (recorded; the decision predates this record)
- Enforced by: `tools/check-forbid-unsafe.sh` + `#![forbid(unsafe_code)]` in each embedded crate

## Context
The DAP decodes untrusted files from removable media on a device with no MMU. A
memory-safety bug on that path is a field defect with no sandbox to contain it.

## Decision
Every embedded crate (`dap-core`, `board-h7a3`, `storage-fat32`, `eink-ssd1677`)
carries `#![forbid(unsafe_code)]`. No `unsafe` block, directly or via a macro.

## Consequences
Peripheral access that genuinely needs `unsafe` is confined to `embassy-stm32`
and `cortex-m`, below our crates — we call their safe wrappers. The escape hatch
is deliberate and loud: lifting the forbid in a crate is a reviewed change to that
crate's root plus `tools/check-forbid-unsafe.sh`. See ADR 0003.
```

Fill the remaining 13 from the spec table (0001, 0002, 0004–0014). For 0011 set `Enforced by: convention`. Cross-link where natural (0002 → 0001; 0012 mentions 0007).

- [ ] **Step 3: Run the registry test (still partial)** — `cd dap && cargo test -p dap-arch-tests --test adr_registry` → `adr_constants_are_well_formed` PASS (full corpus checks arrive in Task 3).

- [ ] **Step 4: Commit** — `git add docs/adr && git commit -m "docs(adr): bootstrap ADRs 0001-0014 from the existing fitness functions"`

---

### Task 3: Registration / sync gate

**Files:**
- Modify: `dap/arch-tests/tests/adr_registry.rs`

**Interfaces:**
- Consumes: `adr::ALL`; the files in `docs/adr/`; `tools/adr-paths.sh` (created in Task 5 — until then, gate check 4 is written but guarded to skip if the sidecar is absent, then un-guarded in Task 5).

- [ ] **Step 1: Write the failing test** — append to `adr_registry.rs`:

```rust
use std::path::PathBuf;
fn repo_root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap() }

#[test]
fn every_adr_is_registered() {
    let root = repo_root();
    let dir = root.join("docs/adr");
    // 1. corpus ↔ table 1:1, and each const's file exists
    let mut files: Vec<String> = std::fs::read_dir(&dir).unwrap()
        .filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".md") && n != "README.md").collect();
    files.sort();
    let mut expected: Vec<String> = adr::ALL.iter().map(|a| format!("{}-{}.md", a.id, a.slug)).collect();
    expected.sort();
    assert_eq!(files, expected, "docs/adr/*.md and adr::ALL disagree");
    for a in adr::ALL { assert!(root.join(a.path()).is_file(), "missing {}", a.path()); }
    // 3. each ADR names an enforcer
    for a in adr::ALL {
        let body = std::fs::read_to_string(root.join(a.path())).unwrap();
        let line = body.lines().find(|l| l.starts_with("- Enforced by:")).unwrap_or("");
        assert!(line.contains('`') || line.contains("convention"),
            "ADR {} has no real `Enforced by`: {:?}", a.id, line);
    }
    // 2. README index lists exactly the registered ADRs
    let readme = std::fs::read_to_string(dir.join("README.md")).unwrap();
    for a in adr::ALL { assert!(readme.contains(&format!("{}-{}.md", a.id, a.slug)), "README missing ADR {}", a.id); }
    // 4. shell sidecar current (skips until Task 5 creates it)
    let sidecar = root.join("tools/adr-paths.sh");
    if sidecar.is_file() {
        let sh = std::fs::read_to_string(&sidecar).unwrap();
        for a in adr::ALL { assert!(sh.contains(&a.path()), "tools/adr-paths.sh missing {}", a.path()); }
    }
}
```

- [ ] **Step 2: Run** — `cd dap && cargo test -p dap-arch-tests --test adr_registry` → PASS (corpus from Task 2 matches; sidecar branch skipped).

- [ ] **Step 3: Mutation-check** — temporarily rename one `docs/adr/*.md`; re-run → FAIL with the disagreement message; restore.

- [ ] **Step 4: Commit** — `git add dap/arch-tests/tests/adr_registry.rs && git commit -m "feat(arch): gate the ADR corpus, table, and index in sync"`

---

### Task 4: Retrofit existing arch-test failure messages to link their ADR

**Files:**
- Modify: `dap/arch-tests/tests/hardware_slices.rs` (the `the_pinmap_is_current`, `the_board_takes_its_pins_from_the_generated_map`, `every_ato_module_has_a_check_build`, `vendored_parts_match_the_specs_picks` messages → append `adr::PINS_ONE_SOURCE.see()` / `adr::HARDWARE_SLICE_RULES.see()`).
- Modify: `dap/sim/tests/no_alloc.rs`, `alloc_policy.rs` (→ `adr::NO_HEAP_AUDIO.see()`), `firmware_step.rs` (→ `adr::ONE_RUN_LOOP.see()`), `stack_highwater.rs` (→ `adr::MEASURED_STACK.see()`), `dap/arch-tests/tests/budget.rs` (→ `adr::STATIC_SRAM_BUDGETS.see()`).

**Interfaces:**
- Consumes: `dap_arch_tests::adr`. (`dap-sim` must `dev-dependencies` include `dap-arch-tests` — add it; it is host/std, test-only, so this is a dev-dep, no target-build impact.)

- [ ] **Step 1:** Add `dap-arch-tests = { path = "../arch-tests" }` under `[dev-dependencies]` in `dap/sim/Cargo.toml`.
- [ ] **Step 2:** In each listed test, change the `assert!`/`panic!` message to end with `… {}", adr::<CONST>.see()`. Example (`no_alloc.rs`): `assert_eq!(allocs, 0, "heap allocation on the audio path ({allocs}). {}", adr::NO_HEAP_AUDIO.see());`
- [ ] **Step 3: Run** — `cd dap && cargo test -p dap-arch-tests -p dap-sim` → PASS (messages only changed; behavior identical).
- [ ] **Step 4: Verify no stray literals** — `grep -rn "docs/adr/" --include=*.rs dap/ | grep -v "src/adr.rs"` → empty.
- [ ] **Step 5: Commit** — `git add dap && git commit -m "refactor(arch): link each fitness-function test to its ADR via adr::see()"`

---

### Task 5: Shell sidecar + wire the shell gates

**Files:**
- Create: `tools/adr-paths.sh`
- Modify: `tools/check-arch-boundaries.sh`, `tools/check-forbid-unsafe.sh`

**Interfaces:**
- Consumes: the same paths as `adr::ALL`. Produces: shell vars `ADR_<CONST>="docs/adr/<id>-<slug>.md"`.

- [ ] **Step 1: Write `tools/adr-paths.sh`** — one line per ADR, LF endings:

```sh
# Shell view of dap/arch-tests/src/adr.rs. Kept in sync by every_adr_is_registered.
ADR_HEXAGONAL_PORTS="docs/adr/0001-hexagonal-ports-and-adapters.md"
ADR_SLICES_DONT_CROSS_IMPORT="docs/adr/0002-vertical-slices-dont-cross-import.md"
ADR_NO_UNSAFE="docs/adr/0003-no-unsafe-on-the-embedded-path.md"
# … one per ADR, matching adr::ALL …
```

- [ ] **Step 2:** In `check-arch-boundaries.sh`, `source "$(dirname "$0")/adr-paths.sh"` and append `echo "See $ADR_HEXAGONAL_PORTS"` (and `$ADR_SLICES_DONT_CROSS_IMPORT`) to its failure branch. Same for `check-forbid-unsafe.sh` with `$ADR_NO_UNSAFE`.
- [ ] **Step 3:** Un-guard sidecar check 4 in `adr_registry.rs` (remove the `if sidecar.is_file()` wrapper so a missing sidecar now fails).
- [ ] **Step 4: Run** — `bash tools/check-arch-boundaries.sh; bash tools/check-forbid-unsafe.sh; cd dap && cargo test -p dap-arch-tests --test adr_registry` → all PASS.
- [ ] **Step 5: Commit** — `git add tools dap/arch-tests/tests/adr_registry.rs && git commit -m "feat(arch): single-source ADR paths for the shell gates"`

---

### Task 6: New gate for ADR 0012 (firmware targets H7A3)

**Files:**
- Create: `dap/arch-tests/tests/target_is_h7a3.rs`

- [ ] **Step 1: Write the failing test:**

```rust
use dap_arch_tests::adr;
#[test]
fn the_firmware_target_is_h7a3() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let cargo = std::fs::read_to_string(root.join("board-h7a3/Cargo.toml")).unwrap();
    assert!(cargo.contains("stm32h7a3zi"), "board-h7a3 must enable the embassy-stm32 stm32h7a3zi feature. {}", adr::TARGET_IS_H7A3.see());
    let cfg = std::fs::read_to_string(root.join("board-h7a3/.cargo/config.toml")).unwrap();
    assert!(cfg.contains("STM32H7A3ZITxQ"), "probe-rs chip must be STM32H7A3ZITxQ. {}", adr::TARGET_IS_H7A3.see());
}
```

- [ ] **Step 2: Run** — `cd dap && cargo test -p dap-arch-tests --test target_is_h7a3` → PASS (both facts already hold today).
- [ ] **Step 3:** Update ADR 0012's `Enforced by:` line to name `the_firmware_target_is_h7a3` in `tests/target_is_h7a3.rs`.
- [ ] **Step 4: Commit** — `git add dap docs/adr/0012-firmware-target-is-h7a3.md && git commit -m "feat(arch): assert the firmware target is STM32H7A3 (ADR 0012)"`

---

### Task 7: Reconcile the stale AGENTS.md

**Files:**
- Modify: `AGENTS.md` (top banner only)

- [ ] **Step 1:** Insert at the very top, above the existing repo-layout note:

```markdown
> ⚠ **SUPERSEDED — historical v1 salvage.** The body below describes the retired
> v1 design (STM32H743ZI, ES9038Q2M DAC, rubato, on-device thiserror). The
> authoritative, current records are **`docs/adr/`** (the decisions) and
> **`docs/ARCHITECTURE.md`** (the v2 system on STM32H7A3 + CS43131). Do not take
> anything below as current guidance.
```

- [ ] **Step 2: Commit** — `git add AGENTS.md && git commit -m "docs: mark AGENTS.md superseded; point to docs/adr + ARCHITECTURE.md"`

---

### Task 8: Wire into lefthook + CI

**Files:**
- Modify: `lefthook.yml`, `.github/workflows/ci.yml`

- [ ] **Step 1:** In `lefthook.yml` `pre-commit.commands`, add:

```yaml
    adr-registry:
      run: cd dap && cargo test -p dap-arch-tests --test adr_registry --quiet
```

- [ ] **Step 2:** Confirm `cargo xtask verify` already runs `cargo test -p dap-arch-tests` (pre-push); if the ADR tests are not picked up, add `--test adr_registry --test target_is_h7a3` to its test invocation in `xtask/src/`.
- [ ] **Step 3:** In `.github/workflows/ci.yml`, in the job that runs `dap-arch-tests` (alongside `hardware_slices`), ensure `adr_registry` and `target_is_h7a3` run (they do if it runs the whole crate's tests; otherwise name them).
- [ ] **Step 4: Run** — `bash -c 'cd dap && cargo test -p dap-arch-tests'` → PASS; `cargo xtask verify` → green (modulo the known sibling-path issue).
- [ ] **Step 5: Commit** — `git add lefthook.yml .github/workflows/ci.yml xtask && git commit -m "ci(arch): run the ADR registry gate in pre-commit and CI"`

---

## Self-Review

**Spec coverage:** §A corpus → Task 2; §B constants file → Task 1, shell side Task 5; §C registry gate → Task 3 (+un-guard Task 5); §D bootstrap set → Task 2 (content) + Task 6 (0012 gate); §E AGENTS.md → Task 7; §F lefthook+CI → Task 8. Retrofit (acceptance 2–3) → Task 4. All spec sections mapped.

**Placeholder scan:** code shown for every code step; ADR corpus has a full worked example + an exact template + a concrete source (ARCHITECTURE.md §12 + spec table); no "TBD"/"handle edge cases".

**Type consistency:** `Adr{id,slug,title}`, `path()`, `see()`, `ALL` used identically across Tasks 1/3/4/5/6. Const names (`NO_HEAP_AUDIO`, `PINS_ONE_SOURCE`, `TARGET_IS_H7A3`, …) match between `adr.rs` (Task 1) and the tests that consume them (Tasks 4/6).
