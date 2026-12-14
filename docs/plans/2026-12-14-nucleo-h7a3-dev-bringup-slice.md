# NUCLEO-H7A3ZI-Q dev-board vertical slice

- Status: design spec (pre-implementation)
- Date: 2026-12-14
- Sub-project: 2 of 2. Depends on
  `2026-12-14-adr-system-and-arch-test-linkage.md` (its board-profile gate links
  to a NUCLEO ADR through that system).

## Why

`board-h7a3` targets the STM32H7A3 and flashes via
`probe-rs run --chip STM32H7A3ZITxQ`, but every port is a Phase-E stub:
`eink-ssd1677` "has never driven a physical panel", `storage-fat32` "has nothing
to read". A physical **NUCLEO-H7A3ZI-Q** (already justified as line 1 of
`docs/bom/DEV-BOM.md` — "somewhere to run `cargo run -p board-h7a3` today") is the
vehicle to start Phase-E bring-up on real silicon before the custom PCB exists.

This slice delivers the **knowledge and the seam**, not the drivers: documentation
of how each peripheral wires to the NUCLEO and maps to the hexagonal ports, plus
the firmware scaffolding that makes the NUCLEO a *board profile* — so going from
dev to the production board, or swapping a dev component, is a config change, not
a rewrite. Real SAI/SD/e-ink/controls drivers and the physical hookup come after.

## Scope

In scope: the bring-up doc, the board-profile seam in firmware (stubs still
selected), the hand-authored NUCLEO pin table + its gate, the consolidated
dev-parts section, the `probe-rs` toolchain setup, and the live-board
verification procedure.

Out of scope (explicitly "afterwards"): real Phase-E driver implementations,
physical soldering/wiring, re-running the distributor sourcing scrape, and
modelling the NUCLEO in atopile (it is a fixed-pinout dev board, not a PCB we
route).

## A. The board-profile seam (firmware)

`dap-hw-spec` gains a **board-profile** axis. Today's generated `pinmap.rs`
(STM32H743ZIT6, the custom PCB) becomes the **`production`** profile. A new
**hand-authored** `nucleo-h7a3` profile records, per port-peripheral, the
STM32H7A3ZI pin *and* its NUCLEO Zio/Morpho header position, so the firmware pin
table and the doc's wiring table share one source.

- Selection by cargo feature on `board-h7a3`: `--features board-nucleo` (dev) vs
  default (production). `dap-core` stays pin-free; the `App<…>` alias and all
  adapters are untouched — only the pin provider changes. **Swapping boards =
  flipping a feature.**
- A dev component is swapped the same way: the adapter takes its pins as
  parameters (per ADR 0001 / 0007), so changing, say, which Zio pins carry SPI
  edits one row of the dev profile, nothing else.

### Why the profile can be hand-authored while production is generated

Production pins are generated from `.ato` (one source, gated by
`the_pinmap_is_current`). The NUCLEO has no `.ato` — its pinout is fixed by ST's
board, read from UM2407/UM2408 and the STM32H7A3 datasheet AF tables. So the dev
profile is hand-authored against those datasheets and guarded by a *legality*
gate instead of a *generation-equivalence* gate.

### New gate (links its ADR via the sub-project-1 mechanism)

`the_nucleo_profile_is_legal` in `dap/arch-tests`:

1. every pin in the dev profile is a real STM32H7A3ZI pin exposed on a NUCLEO
   Zio/Morpho header (checked against a committed header-pin allow-list);
2. no two signals share a pin;
3. every port the board wires has its required signals present;
4. the bring-up doc's wiring table matches the dev profile (one source; doc can't
   drift) — the same "generated/committed agree" discipline as `the_pinmap_is_current`.

The decision ("the NUCLEO is a board profile, selected by feature, pins
hand-authored-and-gated") is recorded as an ADR (next free number) and this
gate's failure message links it via `adr::*.see()`.

## B. Wiring map + staged bring-up (the doc)

Deliverable: `docs/hardware/NUCLEO-H7A3ZI-Q-BRINGUP.md`. Core content is a
per-port table: **port → peripheral (DEV-BOM part) → STM32H7A3 signal → MCU pin →
Zio/Morpho header position**. Exact pins are authored during implementation from
UM2407/UM2408 + the STM32H7A3 datasheet AF tables + STM32CubeMX, cross-checked for
free, SAI/SDMMC/SPI-capable Zio pins. The 3.3 V domain is documented as a checked
fact (NUCLEO IO, CS43131, SSD1677, microSD are all 3.3 V → **no level shifting**).

Staged bring-up order (documented in full; executed later one port at a time, per
ADR 0007 one-adapter-swap-at-a-time):

1. **Board alive** — flash + RTT; the stub `firmware::step` loop ticks on real
   silicon. *(This slice's scaffolding delivers exactly this.)*
2. **Controls** (buttons/encoder → GPIO) — trivial wiring; proves the input path.
3. **Storage** (microSD breakout → SDMMC1) — `storage-fat32` is already written.
4. **Display** (e-ink → SPI) — `eink-ssd1677` is already written; needs the panel.
5. **Audio sink** (CS43131 → SAI/I²S + the 44.1/48 k MCLK oscillator mux) — the
   headline, and the hardest (QFN-40 DAC on a breakout).
6. **Power** (battery/fuel-gauge) — optional on dev (NUCLEO is USB-powered).

## C. Parts

The doc *references* the already-scraped `docs/bom/DEV-BOM.md` (verified
2026-12-06; it lists the board, ST-LINK, microSD breakout + cards, CS43131 +
QFN breakout, MCLK oscillators + mux, e-ink FPC connector, LiPo). It adds a
**"dev desk kit"** section for the items a distributor API does not sell: the
Good-Display **GDEM0397T81P** panel (direct), a solderless breadboard + DuPont
jumpers, the QFN-40 breakout assembly (PA0071 + hand-solder), Zio/Morpho stacking
headers, and an optional logic analyzer for I²S/SPI bring-up. No re-scrape.

## D. Toolchain + live verification

- Install **`probe-rs`** (absent today) in the way that works on this Windows
  host; record the exact command in the doc. The runner is already
  `probe-rs run --chip STM32H7A3ZITxQ`.
- Verification procedure (documented, and the acceptance gate for "the board is
  usable"): `probe-rs list` shows the ST-LINK; `probe-rs info --chip
  STM32H7A3ZITxQ` reads the IDCODE; `cargo run -p board-h7a3 --features
  hardware,board-nucleo` flashes and streams RTT from the stub loop.
- **Known blocker, documented:** as of 2026-12-14 the board does not enumerate on
  the dev PC (no `VID_0483`, no VCP, no `NODE_H7A3` drive) — most likely a
  charge-only micro-USB cable or wrong port (ST-LINK is CN1). The doc records the
  expected-good signs so the state is self-diagnosable.

## E. Conventions honored

Conventional Commits; AGPL-3.0; lefthook pre-commit/pre-push; `cargo xtask
verify`; arch-boundary gates (no pins in `dap-core`); committed tables reviewed in
diffs; LF endings on `memory.x`. The new ADR(s) and gate follow sub-project 1's
system.

## Acceptance criteria

1. `docs/hardware/NUCLEO-H7A3ZI-Q-BRINGUP.md` exists, cross-linked from
   `ARCHITECTURE.md` (Phase E) and `docs/bom/DEV-BOM.md`, with the full per-port
   wiring table and the staged order.
2. `board-h7a3` builds for `thumbv7em-none-eabihf` under both default (production)
   and `--features board-nucleo`; the NUCLEO build selects the dev profile.
3. `the_nucleo_profile_is_legal` passes and fails under each §A mutation.
4. The board-profile decision is an ADR, linked from the gate via `adr::*.see()`.
5. The bring-up doc's wiring table and the dev profile agree (gate 4 of §A).
6. The ports remain stubs; no real driver is implemented in this slice.
