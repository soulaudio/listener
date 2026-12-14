# ADR system + architecture-test ↔ ADR linkage

- Status: design spec (pre-implementation)
- Date: 2026-12-14
- Sub-project: 1 of 2 (this is the foundation; the NUCLEO dev-board slice —
  `2026-12-14-nucleo-h7a3-dev-bringup-slice.md` — adopts this convention and is
  built after it).

## Why

The listener repo already enforces its architecture with **fitness functions**
(`ARCHITECTURE.md §12`): a dozen CI/pre-push gates that fail on drift. What it
does *not* have is a **decision record** — a reader who hits one of those gates
sees a test failure, not the reasoning that makes the rule a deliberate choice
rather than an accident. The sibling `soul-player-ng` solved this with
`docs/adr/` (19 ADRs, each enforced by a named test). This spec brings that
convention here, and tightens one thing player-ng left loose: player-ng names
its ADR in each test's prose (`"see docs/ARCHITECTURE.md"`), a hardcoded string
per test that rots independently. Here, **every test links its ADR through one
constants file**, so a path can be wrong in exactly one place and a gate catches
even that.

Two rules govern the whole system (lifted from player-ng's README and kept):

> A decision worth an ADR is worth a test; a test that guards an architectural
> boundary is worth an ADR.

## Scope

In scope: the `docs/adr/` corpus, the single ADR-path constants module, the
registration/sync gate, retrofitting existing arch tests to link their ADR,
reconciling the stale `AGENTS.md`, and wiring all of it into lefthook + CI.

Out of scope: any *new* architectural rule (this records and links what already
holds); the NUCLEO board-profile decisions (those are authored as ADRs by
sub-project 2, using the mechanism this spec builds).

## A. ADR corpus (`docs/adr/`) — mirrors soul-player-ng

- `docs/adr/README.md`: intro, the **Format** block, the **Index** table
  (`ADR | Decision | Enforced by`), and the "policy guards are not ADRs" note
  (perf budgets, i18n completeness, etc. fail the build but record product
  policy, not structure).
- One file per decision, `NNNN-kebab-title.md`:

  ```
  # ADR NNNN: <title>

  - Status: Accepted | Superseded by ADR-NNNN | Deprecated
  - Date: <recorded-on; the decision itself may predate it>
  - Enforced by: <test fn + file>, or "convention" when there is no test

  ## Context       what forces make this a real decision
  ## Decision      the rule, stated so compliance is distinguishable from violation
  ## Consequences  the trade-offs, the sanctioned escape hatch, and how it is enforced
  ```

- ADRs cross-link related ADRs by relative markdown link (e.g. ADR 0002 →
  `[ADR 0001](0001-….md)`), exactly as player-ng does.

## B. The single ADR-path constants file (the hard requirement)

One source of truth for ADR paths: **`dap/arch-tests/src/adr.rs`** (the
`dap-arch-tests` crate gains a `lib.rs` exposing `pub mod adr;`). Shape:

```rust
pub struct Adr { pub id: &'static str, pub slug: &'static str, pub title: &'static str }

// `dap-arch-tests` is a host/std test crate, so `String`/`format!` are available.
impl Adr {
    /// Repo-root-relative path. Built from the constant — never written out by hand.
    pub fn path(&self) -> String { format!("docs/adr/{}-{}.md", self.id, self.slug) }
    /// The text every failing arch test ends with.
    pub fn see(&self) -> String { format!("See ADR {}: {}", self.id, self.path()) }
}

pub const HEXAGONAL_PORTS: Adr = Adr { id: "0001", slug: "hexagonal-ports-and-adapters", title: "…" };
// … one const per ADR …
pub const ALL: &[&Adr] = &[&HEXAGONAL_PORTS, /* … */];
```

- **No arch test contains a literal `docs/adr/…` path.** A test that enforces a
  rule interpolates `adr::HEXAGONAL_PORTS.see()` into its failure message and
  names the same const in its doc comment.
- `adr.rs` is **hand-maintained** (not generated): it is small, it is the
  single place, and the registration gate below makes hand-editing safe. (This
  is the one deviation from the `pinmap.rs` generate-and-gate pattern, justified
  because there is no upstream artifact to generate *from* — the ADR files and
  this table are peers that must agree, which a gate checks directly.)
- **Shell gates** (`tools/check-arch-boundaries.sh`, `check-forbid-unsafe.sh`)
  must link ADRs from the same source. A tiny committed sidecar
  `tools/adr-paths.sh` (`ADR_HEXAGONAL_PORTS="docs/adr/0001-…md"` …) is the
  shell view of `adr.rs`; the registration gate asserts the two agree, so there
  is still exactly one authoritative list and the shell copy cannot drift.

## C. Registration / sync gate

New test `every_adr_is_registered` in `dap/arch-tests/tests/adr_registry.rs`
(text-only, runs without the embedded toolchain, like the existing
`hardware_slices.rs`). It asserts, over committed files:

1. **1:1 corpus ↔ table** — every `docs/adr/*.md` except `README.md` has exactly
   one `Adr` const in `ALL`, and every const's `path()` resolves to a file that
   exists.
2. **Index current** — the README Index table lists every registered ADR and no
   others (same id/title/slug).
3. **Each ADR names an enforcer** — an ADR's `Enforced by:` line is a real test
   fn + file, or the literal `convention`.
4. **Shell sidecar current** — `tools/adr-paths.sh` has one var per ADR with the
   matching path.

Mutation-tested like the repo's other gates: adding an unregistered ADR file,
renaming a slug without updating the table, a dead `Enforced by` reference, and a
stale sidecar each fail.

## D. Bootstrap ADR set

One ADR per existing decision. Status `Accepted`; `Date` = 2026-12-14 (recorded;
decisions predate it). Enforcers are the *existing* gates unless noted.

| ADR | Decision | Enforced by |
|-----|----------|-------------|
| 0001 | Hexagonal ports & adapters; `dap-core` names no pin/peripheral | `tools/check-arch-boundaries.sh`; `the_firmware_core_names_no_pin_or_peripheral` |
| 0002 | Vertical feature slices never import each other | `tools/check-arch-boundaries.sh` |
| 0003 | No `unsafe` on the embedded path | `tools/check-forbid-unsafe.sh` + `#![forbid(unsafe_code)]` |
| 0004 | No heap on the audio path | `dap/sim/tests/no_alloc.rs`, `alloc_policy.rs` |
| 0005 | Static AXI-SRAM memory budgets | `dap/arch-tests/tests/budget.rs` + compile-time `assert!` in `board-h7a3` |
| 0006 | Stack headroom measured in QEMU, not reasoned | `tools/mcu-stackprobe`; `stack_highwater.rs` |
| 0007 | Pins have one generated source of truth (`.ato` → `pinmap.rs`), committed and reviewed | `the_pinmap_is_current`, `the_board_takes_its_pins_from_the_generated_map` |
| 0008 | `soul-audio-core` pinned for reproducible builds | `.github/soul-audio-core.pin` + pin-drift job |
| 0009 | Banned deps (`epd-waveshare`, `minimp3`) | CI *Architecture boundaries* `cargo tree` grep |
| 0010 | One `firmware::step` run-loop the board and sim both drive (test-what-you-ship) | `dap/sim/tests/firmware_step.rs` |
| 0011 | One resident decoder, `PRELOAD = 0`, gapless via the output ring | `convention` (documented; add a sim assertion if cheap) |
| 0012 | Firmware targets STM32H7A3; the production PCB is modeled on STM32H743 — a deliberate split | **new** `the_firmware_target_is_h7a3` (asserts the `embassy-stm32` feature + probe chip string) |
| 0013 | AAC/HE-AAC deliberately not decodable (patent/licensing) | `dap-hw-spec` `licensing.rs` gate |
| 0014 | Hardware slice rules: `main.ato` is the only file naming concrete impls; every `.ato` module has a `check-` build; vendored parts match the spec's picks | `dap/arch-tests/tests/hardware_slices.rs` |

Only 0011 (convention) and 0012 (new one-line gate) need test work; the rest
retrofit an `Enforced by` line + the `adr::*.see()` message into tests that
already exist.

## E. Reconcile the contradiction

`AGENTS.md` still describes the retired v1 (STM32H743ZI, ES9038Q2M DAC, `rubato`,
`thiserror`/`anyhow` on-device, multi-task spawn model) — all contradicted by the
current `ARCHITECTURE.md` (H7A3, CS43131, `soul-audio-core`, no on-device
`thiserror`, single run-loop). Action:

- Add a prominent **superseded banner** at the top of `AGENTS.md`: it is historical
  v1 salvage; the authoritative records are `docs/adr/` + `ARCHITECTURE.md`. Keep
  the file (git history / v1 crates still reference it) but make it unreadable as
  current guidance.
- No two ADRs may contradict; the registration gate plus review enforce that a new
  ADR superseding another sets the older one's `Status: Superseded by ADR-NNNN`.

## F. lefthook + CI

- **pre-commit** gains the fast text gate: `cargo test -p dap-arch-tests --test adr_registry`
  (seconds; no toolchain), alongside the existing fmt/clippy checks in `lefthook.yml`.
- **pre-push** already runs `cargo xtask verify`; the ADR-linked arch tests ride it
  with everything else, and `adr_registry` is included.
- **CI** gains the same `adr_registry` test in the test job (mirrors how
  `hardware_slices` runs), so the gate holds even if a contributor skipped
  `lefthook install`.

## Acceptance criteria

1. `docs/adr/` exists with the README (format + index) and ADRs 0001–0014.
2. `dap/arch-tests/src/adr.rs` is the only place any `docs/adr/…` path is written;
   `grep -rn 'docs/adr/' --include=*.rs dap/` outside `adr.rs` returns nothing.
3. Each listed enforcing test ends its failure message with `adr::X.see()`.
4. `every_adr_is_registered` passes and fails under each of the four mutations in §C.
5. `AGENTS.md` carries the superseded banner.
6. `adr_registry` runs in pre-commit, pre-push (`xtask verify`), and CI.
7. `cargo xtask verify` is green locally (modulo the known sibling-path issue noted
   in the NUCLEO spec's toolchain section).
