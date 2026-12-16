# `eink-bench` — agentic-first e-ink measurement + benchmark framework — Design

**Status:** approved 2026-12-16 (brainstorming). First sub-project of the S+ e-ink
display subsystem (GitHub milestone #4, epic #112, this issue #106). Next:
implementation plan (writing-plans).

**Goal:** Build — and *validate hard* — the measurement/benchmark framework the whole
S+ e-ink effort iterates on. It must be **agentic-first**: one command, structured
machine-parseable output, and numbers trustworthy enough that every later change
(custom LUTs, window sizing, SPI clock) is a measured decision, not a guess. We build
this **before** the refresh engine so the engine is developed against real data.

## Why this first

The research (epic #112) proved the ≥4× target is real on this silicon, but only *if
measured*: vendor waveforms are conservative, custom LUTs reclaim the margin, and the
only way to know we hit 40–80 ms A2 (vs 300 ms stock) is to time it on hardware,
repeatably. A trustworthy bench is the prerequisite for the engine. "Build the ruler
before the thing you measure."

## Non-goals (explicitly later sub-projects)

- The smart refresh *engine* (#107) — this framework only *measures* the driver's
  existing modes and whatever modes the engine later adds.
- Driver changes beyond what's needed to invoke each mode for timing (custom LUTs,
  A2-tiny-window are #107).
- True electrical power measurement — the dev board has no panel-current sensor, so
  power is **modeled** from measured timing × researched mA (flagged everywhere); an
  external INA219 is a later decision (#111).

## Architecture

Three cooperating pieces, following the repo's existing measurement culture (the SD
`bench`, the display `doctor`, `tools/mcu-stackprobe`):

```
cargo xtask bench [--on host|board] [--selftest] [--compare base.json] [--out f.json]
        │
        ├─ (board) flash a release bench firmware → stream RTT → parse `BENCH {…}` lines
        ├─ (host)  run host benchmarks (SPI byte counts, memory footprint)
        └─ render a table + write bench-results.json  ← the agent reads the JSON
```

1. **Bench firmware** — `board-h7a3`, feature `eink-bench` (gated like `display-bringup`,
   reusing its SPI1/GPIO + driver setup). For each refresh mode the driver exposes
   (`full`, `fast`/DU, `partial`-full, `partial`-window; A2 and tiny-window added later
   by #107), it: draws a fixed pattern, runs the mode **N times** (default 30) timing
   each with `embassy_time::Instant`, and emits **one structured line per mode** over
   RTT:
   ```
   BENCH {"mode":"partial_full","n":30,"median_ms":298,"p95_ms":312,"min_ms":291,
          "max_ms":320,"stdev_ms":6.4,"stock_ms":300,"target_ms":75,"speedup":1.0,"pass":false}
   ```
   Also emits `init_ms`, the BUSY-asserted flag per mode, and a run header
   (`BENCH_META {"panel":"Waveshare37","w":280,"h":480,"spi_hz":...,"temp_c":...}`).

2. **`cargo xtask bench` orchestrator** (host, root xtask — shells into `dap/`, same
   pattern as `preview`/`gate`): flashes the release firmware, captures a bounded RTT
   window, parses every `BENCH`/`BENCH_META` line, renders a human table
   (`mode │ median │ p95 │ vs-stock │ target │ PASS/FAIL`), and writes
   `bench-results.json`. Flags: `--selftest` (gate, below), `--compare base.json`
   (diff medians vs a stored baseline, flag regressions >5%), `--out <path>`,
   `--on host` (host-only benches).

3. **Host benchmarks** (fast, no hardware): **SPI upload bytes/time per mode** from the
   golden-SPI capture (`epd-ssd167x/tests`), proving upload is negligible vs waveform;
   and **memory footprint** (`size_of` of driver/engine/framebuffers vs the SRAM
   budgets in `arch-tests/tests/budget.rs`). Emitted in the same JSON schema.

## Output schema (the agentic contract)

`bench-results.json`:
```json
{ "meta": {"panel":"Waveshare37","w":280,"h":480,"spi_hz":15000000,"temp_c":24,
           "git":"<sha>","profile":"release"},
  "measurements": [
    {"mode":"partial_full","unit":"ms","n":30,"median":298,"p95":312,"min":291,
     "max":320,"stdev":6.4,"stock":300,"target":75,"speedup":1.0,"pass":false,
     "busy_asserted":true,"floor_reason":null},
    {"mode":"spi_upload_1plane","unit":"ms","median":1.12,"bytes":16800, …},
    {"mode":"mem_framebuffer","unit":"bytes","value":16800,"budget":96000,"pass":true}
  ]}
```
One flat `measurements` array, each with `mode`+`unit`, so the agent greps/parses
without special cases. `floor_reason` (string|null) documents where physics caps us
(e.g. `"4-gray particle transit; 4x impossible"`) so a `pass:false` that is a physical
limit is distinguished from a regression.

## Self-validation — the gate (`cargo xtask bench --selftest`)

No real numbers are trusted until this is green. It runs on hardware and asserts:
- **Clock accuracy:** the firmware times a known `Timer::after(1000 ms)`; must read
  1000 ± 5 ms (0.5 %). Proves the `Instant` timebase. Emitted as
  `{"mode":"selftest_clock","measured":1000.0,"expected":1000.0,"err":1.8,"pass":true}`.
- **Repeatability:** each mode's `stdev/median < 5 %` within a run, **and** the xtask
  flashes+runs the whole suite **3 times** and asserts the per-mode medians agree
  within 5 % across flashes. High variance ⇒ the tool is untrustworthy; fix it first.
- **Physics sanity:** measured bands must hold — full-GC ∈ [1500, 3500] ms, partial ∈
  [80, 600] ms, (A2 when present) ∈ [24, 300] ms. Out-of-band ⇒ the harness is wrong,
  not the panel; fail loudly.
- `--selftest` exits non-zero (and prints which check failed) if any gate fails, so CI
  / the agent can rely on it.

## Error handling

- BUSY never asserts (the bring-up failure) ⇒ a mode's `busy_asserted:false` + the
  measured time flagged; the doctor's wire-suspect list is reprinted. The bench still
  reports (a fast "refresh" is itself a signal).
- Probe/USB wedge, flash failure ⇒ the xtask surfaces the error and exits non-zero
  (same bounded-`timeout probe-rs run` + replug guidance already in use).
- A panel in deep-sleep from a prior run ⇒ the firmware's `init()` HW-resets first;
  the first measurement of a run is discarded as warm-up.

## Testing

- **Host:** unit-test the JSON parser + the table renderer + the `--compare` diff
  against fixture `BENCH` lines (no hardware). Golden-SPI byte-count bench is itself a
  host test.
- **Hardware:** `cargo xtask bench --selftest` is the acceptance gate; a full
  `cargo xtask bench` must produce a complete table + valid JSON; I (the agent) run it
  3× and confirm reproducibility before declaring the framework done.

## Deliverables / acceptance

- `cargo xtask bench --selftest` green on hardware.
- `cargo xtask bench` prints the table + writes `bench-results.json` (schema above).
- Host parser/renderer/compare unit-tested.
- A baseline `bench-results.json` committed as the "stock driver" reference the engine
  (#107) is measured against.
- Numbers reproducible run-to-run (the self-validation proves it).

## Interfaces the implementer needs

- Reuse `display_bringup`'s SPI1/GPIO + `Ssd167x::<Waveshare37>` construction (blocking
  SPI via `BlockingAsync`; bump `DISPLAY_SPI_HZ` toward 15 MHz as a measured step).
- Driver modes: `refresh_full`, `refresh_fast`, `refresh_partial`,
  `refresh_partial_area(Rectangle)` (8-px X/width aligned), `init`, `sleep` (all async),
  `DisplayError`.
- `obs::info!` → defmt/RTT for the `BENCH`/`BENCH_META` lines (the xtask greps `BENCH`).
- Root xtask pattern: `preview.rs`/`gate.rs` `run_in(dir, args)` subprocess shelling.
- Host memory budgets: `dap/arch-tests/tests/budget.rs`; golden-SPI: `epd-ssd167x/tests`.
