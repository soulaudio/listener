# Firmware Performance Baseline & 5× Feasibility

**Measured 2026-12-17. Host/static only — no flashing (the dev board's SWD is
dead; see `DEBUG-RECOVERY-PLAYBOOK.md`).** This is the persisted baseline the
memory/power work is measured against, plus a rigorous answer to: *can we get
5× on the dimensions that matter?*

## TL;DR — 5× is not reachable on any axis; each is blocked by a measured physical floor

| Axis | Baseline | 5× target | Hard floor (proof) | Max achievable | 5×? |
|---|---|---|---|---|---|
| RAM statics | 509 KiB → **416 KiB** | ≤102 KiB | after the stereo-only cap, the rest is load-bearing — scratch (192 kHz WavPack, #170), convolver FFT (anti-aliasing) | **1.22× APPLIED** (stereo-only, #114); further needs HW | ❌ |
| AXI-SRAM pressure | 509 KiB | ≤102 KiB | the 256 KiB scratch can't leave DMA-capable AXI | ~1.2× | ❌ |
| Stack headroom | 207 KiB | ≥1035 KiB | **total RAM is 1024 KiB** — can't have more headroom than RAM | ~1.6× | ❌ |
| Refresh speed | full 1059 / fast 856 ms | ~210 ms full | panel's **~224 ms hardware busy floor** (measured) | ~1.46× | ❌ |
| Playback battery | ~38–67 h | ~190–335 h | **DAC/amp output stage draws 7 mA**; regulator 1.5 mA → **9.1 mA floor** | ~2–3× | ❌ |
| Standby battery | ~4 years @ 32 µA | — | already shelf-life; nothing to gain | n/a | ✅ already maxed |

The ceilings are **hardware** — the analog output stage, the panel's waveform
physics, the SRAM size, the audio-format block sizes — not software slack we
can optimize away. The one genuine route to 5× on anything is a hardware change
(§4).

---

## 1. Baseline measurements

### 1.1 Memory — `cargo xtask memory` (release, flip-link layout)

```
AXI statics : 509.4 KiB   (.bss 508.3 + .data 0.1 + .uninit 1.0)
FLASH used  : 419.9 KiB   (.text 330.7 + .rodata 88.5 + vtable 0.7)   of 2048 KiB
AHB-SRAM    :   0.0 KiB   (128 KiB region at 0x30000000 — UNUSED)
DTCM        :   0.0 KiB   (128 KiB @ 0x20000000, CPU-only — UNUSED for data)
```

Top statics:

| Static | Size | What |
|---|---|---|
| `SCRATCH` | 256.0 KiB | decoder scratch pool (WavPack `MAX_BLOCK_PCM` = 65 536 i32) |
| `APP_CELL` | 201.4 KiB | the `App` by value (AnyDecoder ~96 KiB + Engine/Deck/resampler/ring) |
| `__embassy_main POOL` | 33.4 KiB | `#[main]` future's across-await locals (incl. epd framebuffer) |
| `SHARED_FB` | 16.4 KiB | 280×480 1bpp display framebuffer |
| misc | ~2 KiB | defmt RTT buffer, volume mgr, rcc clock cache |

Budget: statics 509 + 352 KiB stack reserve = 861 / 1024 KiB → **163 KiB slack**.

### 1.2 Stack — QEMU paint + `-Zemit-stack-sizes` (`tools/mcu-stackprobe`)

```
available stack (AXI − statics) : 514.6 KiB
measured whole-tick peak (QEMU) : 308.0 KiB  → 206.6 KiB headroom
decode-open transient           : ~219.0 KiB
```

Dominant own-frames (all the decode path): Matroska 93 / AudioPlayer 90 / Deck
85 / FLAC 81 / Opus 64 KiB. Display render is negligible (`menu::render` 568 B;
`App::render` ~90 KiB and fits). **The stack is decode-bound, not display-bound.**

### 1.3 Refresh — on-panel measured (eink-bench, Waveshare 3.7"/SSD1677)

| Mode | Busy time | Note |
|---|---|---|
| Full (GC) | 1059 ms | full waveform, de-ghost |
| Fast (DU) | 856 ms | |
| Partial | 526 ms | windowed |
| A2 fast-LUT | 262 ms | tuned frame-rate byte (from 382 ms default = **1.46×**) |
| **Fixed floor** | **~224 ms** | panel's irreducible per-refresh busy minimum |

### 1.4 Battery — host energy model (`dap_core::power::model`)

Datasheet-grounded estimate, **not** silicon-measured (needs a coulomb counter
on the real pack). Pack: Akyga LP623255, **1100 mAh / 4.07 Wh**.

| Component | Playback current | Source |
|---|---|---|
| CPU (blended, DVFS to ~60–160 MHz + WFI) | ~12–18 mA | run-current table, duty cycle |
| DAC/amp (CS43131) | **7 mA** | Cirrus DS1155F2 |
| microSD (time-avg) | 2 mA | bursty reads + ring |
| E-ink display (refresh-policy avg) | 2 mA | bistable; only refresh costs |
| Regulator fixed loss | 1.5 mA | buck switching/control |
| **System total** | **~22–27 mA** | → **~38–67 h** modeled playback |
| Standby (Stop mode) | **32 µA** | ~4 years — effectively shelf-life |

---

## 2. 5× feasibility — the proofs

### 2.1 RAM / AXI pressure — max ~1.16×, floor ≈ 438 KiB (measured against the source)

5× means 509 → ≤102 KiB. The irreducible floor for *this* feature set
(7-format gapless lossless + e-ink UI), after reading the actual sizing in
`soul-audio-core`:

```
decoder scratch (WavPack MAX_BLOCK_PCM, 192 kHz-bound — see below)  256 KiB
resident AnyDecoder (after Matroska externalization, MP3 binds)     ~44 KiB
Engine/Deck/resampler/output-ring                                  ~105 KiB
display framebuffer                                                 ~16 KiB
embassy #[main] POOL                                                ~17 KiB
                                                                ─────────────
floor                                                              ~438 KiB
```

509 / 438 = **1.16×**, and even that needs the one real lever (Matroska
externalization). The levers, verified against the source:

- **The 256 KiB scratch is NOT safely reducible.** `wavpack::MAX_BLOCK_PCM =
  65536` is a staging split point sized so a **192 kHz** WavPack stream fits;
  issue **#170** records that an earlier, smaller value *declined ordinary
  ffmpeg-encoded 192 kHz files*. Capping it re-breaks hi-res playback. (An
  earlier draft of this doc listed a "−64 KiB WavPack cap" win — that was wrong;
  #170 is why.)
- **ALAC multichannel scratch is already stereo-capped** under
  `embedded-profile` (`MAX_CHANNELS = 2` → 28 672 i32, below WavPack's 65 536),
  so it does not bind and there is nothing left to take there.
- The scratch is CPU-working memory that cannot be relocated off the 1 MB AXI
  bank (the 128 KiB AHB-SRAM and 128 KiB DTCM are each too small to hold it).

**Proven: ~1.16× is the safe software ceiling, and it requires a nontrivial
audio-core refactor. The owned board/dap-core crates have no net RAM to give —
every large static is a soul-audio-core audio buffer or the panel framebuffer.**

### 2.2 Stack headroom — max ~1.6×, floor = RAM size

5× of 207 KiB headroom = 1035 KiB, which **exceeds the entire 1024 KiB AXI-SRAM**.
Trivially impossible. Freeing the §2.1 statics lifts headroom to ~340 KiB (1.6×);
that is the mathematical maximum.

### 2.3 Refresh speed — max ~1.46×, floor = 224 ms panel physics

A full refresh is 1059 ms; 5× faster = ~210 ms. The panel's **measured busy
floor is ~224 ms** — the SSD1677 cannot complete a refresh faster than its
waveform clocks out, independent of firmware. The best lever (the A2 fast-LUT)
already achieved **1.46×** (382→262 ms), and 262 ms is already *at* the floor.
**Proven on the panel: 5× faster refresh is physically impossible on this
display.** (A faster panel is the only route — §4.)

### 2.4 Playback battery — max ~2–3×, floor = the DAC draws more than the 5× budget

This is the sharpest proof. 5× of a ~50 h midpoint = ~250 h, which needs the
average system current down to **4.4 mA** (1100 mAh / 250 h).

But the analog output stage — the DAC + amp physically producing the sound —
draws **7 mA by itself** while playing, and the buck regulator burns another
**1.5 mA** fixed. So the hard floor during playback is:

```
I_batt(floor) = 7 mA / 0.92 (regulator) + 1.5 mA = 9.1 mA   →   max ~121 h
```

**9.1 mA > the 4.4 mA that 5× requires.** The component that makes the music
costs more than the *entire* 5×-battery budget, before a single CPU cycle, SD
read, or pixel. Even driving CPU, SD, and display to zero (impossible), the
ceiling is ~121 h ≈ **2–3×** the baseline. **Proven from the energy model: 5×
playback battery is impossible on this analog section.** (Bluetooth is *worse*,
not better — radio ~16–28 mA with the DAC off, ~2:1 against wired.)

### 2.5 Standby battery — already maxed

Stop mode is 32 µA ≈ 4 years at 1100 mAh. That is already battery shelf-life;
"5×" is meaningless and there is nothing to optimize.

---

## 3. What IS achievable (the honest roadmap)

These are real, worth doing — they just aren't 5×:

### Measured optimization campaign (2026-12-17, soul-audio-core in scope)

A measure-every-step pass reading the actual source. Baseline **509.4 KiB**.
**Result: 509.4 → 416.3 KiB (1.22×), applied and validated** — but only after a
product decision (stereo-only, [listener#114](https://github.com/soulaudio/listener/issues/114)).
The two *pure* optimizations tried first were both unsafe (below); the real win
required deciding the device drops multichannel playback. The campaign's lasting
finding: every large audio buffer is load-bearing, so RAM moves only when a
capability does.

| Iteration | Candidate | Verdict |
|---|---|---|
| 1 | **Resampler stereo cap** — `resample::MAX_CHANNELS` ungated at 8 looked like the oversight the decoders' stereo-caps missed. Capping to 2 measured a clean −15 KiB (APP_CELL 201.4 → 186.4). | **⛔ REVERTED — unsafe.** The resampler is built with the **source** channel count (`make_resampler(track.channels, …)`) and runs *before* the stereo fold. `Deck::channel_map` downmixes **3..=8-channel** sources to the stereo sink, and PCM (WAV/AIFF) is **not** channel-capped on embedded — so a 6-ch WAV at a non-sink rate constructs `Resampler::new(6, …)`, which the cap rejects. A latent multichannel regression the non-`embedded-profile` tests can't see. The 8-ch history is load-bearing. |
| 2 | **Convolver gate + EQ cap** — `Stage::Convolver` reserves `4×[f32; 512]` = 8 KiB inline, binding the `Stage` enum (~32 KiB across `Chain`), inert on the board's `P = NoStorage`. | **⛔ REVERTED.** Gating the variant leaves the storage generic `P` unused → `E0392`. Clean reclaim needs a `PhantomData` phantom-variant (boilerplate on 4 audio-path arms; `unreachable!` breaks no-panic) or externalizing the FFT buffers into `P` — but `convolve.rs:257` keeps them inline *deliberately*, "so the hot path needs no aliasing against the spectra it reads from `storage`." |

**The honest conclusion:** every large resident buffer the campaign examined is
load-bearing for a real capability — the resampler + `Deck` I/O buffers for
**multichannel-PCM → stereo downmix** (up to 8 source channels), the 256 KiB
scratch for **192 kHz WavPack** (§2.1), the convolver's inline FFT buffers for
**hot-path anti-aliasing**. The audio core is at its functional floor; there is
**no safe software RAM win** without removing a capability.

### ✅ APPLIED: whole-pipeline stereo cap (the product decision)

Per [listener#114](https://github.com/soulaudio/listener/issues/114), the DAP is
a **stereo device** — it declines multichannel files, and the companion import
app downmixes/transcodes them. That decision makes the consistent cap safe:
`channels::MAX_CHANNELS` → 2 (sizes the `Deck`'s `in_buf` = `2560×8×4` = 80 KiB
plus `rs_buf`/`out_buf`/`dsp_buf`, and makes `channel_map` return
`ChannelMismatch` for >2-ch) **and** `resample::MAX_CHANNELS` → 2 in lockstep
(the resampler now never sees >2 ch because `channel_map` declines them first).

| | Before | After | Δ |
|---|---|---|---|
| APP_CELL (`Dap`) | 201.4 KiB | **108.3 KiB** | −93.1 |
| AXI statics | 509.4 KiB | **416.3 KiB** | −93.1 (**1.22×**) |
| available stack | 514.6 KiB | **607.7 KiB** | +93.1 |

Validated: dap suite **54 binaries green** (embedded-profile), soul-audio-core
desktop **21 binaries green** (multichannel downmix preserved for the import
app's default-features path), clippy + fmt clean, and a CI-enforced regression
gate `embedded_audio_pipeline_is_stereo_only` (dap-arch-tests) pins
`channels::MAX_CHANNELS == 2` — which the size budgets alone would NOT catch
(a revert to 8 still fits the 1 MB link). Lives in the pinned sibling → needs a
soul-audio-core commit + a `.github/soul-audio-core.pin` bump to land in CI.

### Two candidates tried first — both unsafe, reverted

- **Resampler cap alone** (−15 KiB): rejected — without the `channels` cap it is
  a multichannel regression (`channel_map` still accepts up to 8, resampler
  rejects >2 → rate-dependent failure). The whole-pipeline cap above fixes this
  by capping both in lockstep.
- **Convolver gate** (~22 KiB): leaves the storage generic `P` unused (`E0392`);
  its FFT buffers are inline *by design* (`convolve.rs:257`, hot-path
  anti-aliasing). Not worth the restructure on a now-256 KiB-slack budget.

### Remaining levers (deferred, non-constrained budget)

| Lever | Gain | Status |
|---|---|---|
| Convolver FFT buffers → `P` | ~22 KiB | fights the deliberate inline-anti-aliasing design |
| Matroska SimpleBlock externalize | ~15 KiB | drops `AnyDecoder` only to the MP3 binder (44 KB); nontrivial byte-arena refactor |
| WavPack `MAX_BLOCK_PCM` cap | — | **unsafe** (§2.1, #170 — re-breaks 192 kHz) |

**Net applied: 0 KiB.** The RAM is already spent on capabilities, not slack.

## 4. The only route to 5× — hardware

Every software ceiling above is set by a physical part. 5× on a given axis means
changing that part:

- **Battery 5×** → a ~5500 mAh pack (5× capacity). The current draw can't drop
  5× (DAC floor), so the only lever is capacity. Impractical for a pocket DAP
  (volume/weight), but it's the honest arithmetic.
- **Refresh 5×** → a different panel. The 224 ms floor is SSD1677/Waveshare-3.7"
  physics; a faster controller/waveform set (or a different display technology)
  is the only path.
- **RAM 5×** → a part with ≥5 MB contiguous DMA-capable SRAM, or dropping
  lossless/gapless. The H7A3's 1 MB AXI is the constraint.

**Recommendation:** treat 5× as a *hardware* target to scope deliberately (pack
size, panel choice) and treat the software roadmap (§3) as the ~1.3–1.6× wins
it realistically delivers. Chasing 5× in firmware alone will not reach it — the
floors above are proven, not pessimistic.
