# SSD1677 datasheet ⇄ Waveshare reference ⇄ `epd-ssd167x` driver correlation

Per-command correlation between the authoritative sources and the in-repo
`epd-ssd167x` driver, after the 2026-12-16 doc-correctness pass. This is the
oracle the golden host tests (`dap/epd-ssd167x/tests/golden_spi.rs`) encode.
**Nothing here is hardware-validated** — the dev board is SWD-dead (see
`[[devboard-swd-fault]]`), so the datasheet + the *working* Waveshare reference
are the oracle, not silicon. The **§5 checklist** is what to confirm on a live board.

## Sources
- **[DS]** Solomon Systech **SSD1677 datasheet Rev 1.0 (Nov 2018)**, `files.waveshare.com/upload/2/2a/SSD1677_1.0.pdf` — §7 command table, §8 command descriptions, §9 operation flow (Fig 9-1), §11 electrical.
- **[WS]** Waveshare **`waveshareteam/e-Paper`** C reference `RaspberryPi_JetsonNano/c/lib/e-Paper/EPD_3in7.c` (`EPD_3IN7_1Gray_Init`/`_Display`/`_Display_Part`, `EPD_3IN7_4Gray_Display`, `EPD_3IN7_Load_LUT`, `EPD_3IN7_Sleep`, `EPD_3IN7_ReadBusy_HIGH`). A documentation reference only — `epd-waveshare` is BANNED (ADR 0009).
- **[DRV]** `dap/epd-ssd167x/src/{driver.rs,panel.rs}` (post doc-correctness fix).

Panels: `Gdem0397t81p` (production, 800×480, `LUTS=None` → OTP waveforms) and
`Waveshare37` (dev, 280×480, `LUTS=Some` → MCU-loaded 1-gray LUTs via `0x32`).
HEIGHT=480 for both; WIDTH differs (central to the X-address row below).

## 1. Per-command correlation (post-fix)

| Cmd | Name | [DS] | [WS] | [DRV] now | Verdict |
|---|---|---|---|---|---|
| `0x12` | SW Reset | reset; BUSY high; RAM kept; §9 "wait 10ms" | `0x12`+300ms fixed | `0x12`+10ms+BUSY poll | ✅ matches DS flow |
| `0x18` | Temp sensor | `0x80`=internal | `0x80` | `0x80` | ✅ |
| `0x0C` | Booster soft-start | Level2 = `AE C7 C3 C0 80` | `AE C7 C3 C0 C0` (undoc E-byte) | `AE C7 C3 C0 80` | ✅ DS Level2 (DRV matches DS; WS deviates) |
| `0x01` | Driver output | MUX=`[9:0]+1`; byte C `{GD,SM,TB}`, **TB=1 Reserved** | `DF,01,00` (480 gates, all 0) | `DF,01,00` **(was `…,02`)** | ✅ **fixed** → GD/SM/TB=0 |
| `0x3C` | Border waveform | `A[7:6]=00`=GS-transition, `A[1:0]`=LUT sel | `03` (LUT3) | `01` (LUT1) | ⚠ GS-transition border, different LUT — cosmetic, verify |
| `0x11` | Data entry | ID `11`=X+Y+ [POR]; `01`=X+Y− | `03` (X+Y+) | `01` (X+Y−) + `y_to_ram` remap | ⚠ panel choice; double-reversal risk — verify |
| `0x44` | RAM-X range | 10-bit, **0..959 (pixels)** | `00,00,17,01` → XEA=279=WIDTH−1 (**px**) | Gdem `00,00,1F,03`→799; WS37 `00,00,17,01`→279 **(was byte-units 99)** | ✅ **fixed** → pixel units, matches WS |
| `0x45` | RAM-Y range | 0..679 (pixels) | `00,00,DF,01` (Y+, 0→479) | `DF,01,00,00` (Y−, 479→0) | ✅ units; direction per `0x11` |
| `0x4E/0x4F` | RAM counters | XAD/YAD (pixels) | — | X in **px** (was bytes), Y reversed | ✅ **fixed** (X); Y per scan dir |
| `0x46/0x47` | Auto-write RAM | fill byte `0xF7`=white, whole RAM; BUSY | `0x46/0x47 ← F7` + BUSY | `0x46/0x47 ← F7` + BUSY | ✅ (DS §7 vs §9 disagree on BW/RED *labels* — a datasheet self-contradiction; DRV follows §9, annotated — do not "fix") |
| `0x24` | Write RAM B/W | **white⇒1, black⇒0**, MSB-first | streams image | 1bpp, 1=white/0=black, MSB-first | ✅ polarity correct |
| `0x26` | Write RAM "red"/old | 2nd plane | 4-gray 2nd plane | dual-plane differential baseline on partial | ✅ standard SSD16xx partial technique |
| `0x32` | Write LUT | **105 bytes** | `Load_LUT` 105B (GC/DU/A2) | 105B; `WS37_1GRAY` byte-identical to WS **(comment was "112"→105)** | ✅ **fixed** comment; LUTs verbatim |
| `0x21` | Display update ctrl1 | 1 byte; `A[7:4]=0100`=bypass red | (unused) | `40,00` (bypass red; 2nd byte undoc, harmless) | ⚠ byte0 ✅; trailing `00` is SSD1680 carry-over |
| `0x22` | Display update ctrl2 | full=`F7`, fast/mode1=`C7`, mode2=`CF`, `FC` **not documented** | init sets `CF`, reused | full `F7`✅, fast `C7`✅, **partial `CF`** (was undoc `FC`) | ✅ **fixed** → documented `CF` (WS-reused) |
| `0x20` | Master activation | runs `0x22` seq; BUSY high; don't interrupt | `0x20`+BUSY | `0x20`+`wait_busy` | ✅ |
| `0x10` | Deep sleep | `A[1:0]`: `00`=normal, `11`=**`0x03`** deep sleep; RAM **not** retained | `0x03` | **`0x03`** **(was `0x01` "preserves RAM")** | ✅ **fixed** → `0x03`, comment corrected |
| `0x7F` | NOP | NOP=`0x7F` | — | `Nop=0x7F` **(was `0xFF`; unused)** | ✅ **fixed** |
| `0x03/0x04/0x2C/0x37` | voltages/VCOM/opt | POR defaults / panel opts | WS writes them | DRV omits (relies on OTP/POR) | note — acceptable for an OTP module; verify |

Dropped dead const `UPDATE_FULL_FAST=0xD7` (undocumented, unused — `refresh_fast`
emits `OTP_FAST=0xC7`).

## 2. Authoritative sequences (the golden oracle)

**[DS §9 Fig 9-1] canonical flow:** Power-on (VCI, 10ms) → SW Reset `0x12` (10ms) →
init (fill RAM `0x46/0x47←F7`, gate `0x01`, size `0x11/0x44/0x45`, border `0x3C`) →
load LUT (temp `0x18`; OTP via `0x22/0x20` or MCU `0x32`) → write image (`0x4E/0x4F/0x24/0x26`),
soft-start `0x0C`, drive `0x22/0x20` (BUSY) → power-off (deep sleep `0x10`).

**[WS] `EPD_3IN7_1Gray_Display_Part` (partial oracle):** `0x44`←window → `0x45`←window →
`0x4E`←`Xstart&0xFF` → `0x4F`←`Ystart` (2B) → `0x24`+region → `Load_LUT(3)`=`0x32`+105B A2 →
`0x20` → BUSY. (`Xend/Yend` inclusive; `Xstart` multiple of 8.)

**[DRV] emitted (asserted byte-exact in `golden_spi.rs`):**
- `init`: `0x12`→`0x18←80`→`0x0C←AE,C7,C3,C0,80`→`0x01←DF,01,00`→`0x3C←01`→`0x11←01`→`0x44←00,00,1F,03`(799)→`0x45←DF,01,00,00`→`0x4E←00,00`→`0x4F←DF,01`→`0x46←F7`(BUSY)→`0x47←F7`(BUSY).
- `refresh_full`: `set_full_window`→`0x24`+48000B→`0x21←40,00`→(`0x32` if `LUTS`)→`0x22←F7`→`0x20`(BUSY).
- `refresh_fast`: same tail but `0x22←C7`.
- `refresh_partial_area(rect)`: `0x11←01`→`0x44`/`0x45`←window(X **px**, Y reversed)→`0x4E`/`0x4F`←counters→`0x24`+region→(`0x32` if `LUTS`)→`0x22←CF`→`0x20`(BUSY)→re-seat `0x4E`/`0x4F`→`0x26`+region (dual-plane baseline).
- `sleep`: `0x10←03`.
- Waveshare37 (`LUTS=Some`) additionally emits `0x32`+105B before `0x22` on every refresh; init X is `0x44←00,00,17,01` (XEA=279).

## 3. BUSY + timing model
- **BUSY active-HIGH** [DS §7/§9]: poll to LOW. DRV polls `is_high`, exits on LOW (2000ms safety timeout; WS has none). DRV omits WS's 200ms post-BUSY settle — consider adding at bring-up.
- HW reset: DRV 20/2/20ms; WS 30/3/30ms (DS: no explicit timing).
- Refresh **durations** are panel/waveform-specific (Good Display / Waveshare module spec), NOT in the controller datasheet: Waveshare 3.7″ ≈ full 3s / partial 0.3–0.6s / fast 1.5s; the `eink-specs` `GDEM0397T81P`/`WAVESHARE_37` descriptors carry these.
- Deep sleep: 1–5µA, **RAM not retained** [DS §11] — wake = HW reset + re-init.

## 4. Fixed in the doc-correctness pass (commit `b6f5ddd`)
X-window byte→pixel units (🔴 the big one — byte units addressed only ~1/8 of each
row); deep-sleep `0x01`→`0x03`; `0x01` byte C `0x02`→`0x00`; partial `0x22` undocumented
`0xFC`→documented `0xCF`; dropped dead `0xD7`; `WriteLut` doc 112→105; `Nop` `0xFF`→`0x7F`.
Also resolved the `X_OFFSET` dual-use (RAM-X = pixels + offset; framebuffer index = x/8, no offset).

## 5. Hardware-validate checklist (do on a live board)
1. **X-window 8px/byte auto-increment** — confirm a full-width flush fills the row (the pixel-unit window relies on the controller advancing 8px per data byte, as the working WS reference implies).
2. **Y-decrement + `y_to_ram` vs WS Y-increment** — confirm no double-reversal (image not vertically mirrored).
3. **Partial `0x22 ← 0xCF`** — confirm it produces a clean partial update (if not, revisit vs `0xFF`/`0xC7`).
4. **Border `0x3C ← 0x01` (LUT1)** vs WS `0x03` (LUT3) — confirm border appearance.
5. **Booster 5th byte `0x80`** (DS Level2) vs WS `0xC0` — if contrast/ghosting is off, try the WS value.
6. **Omitted `0x2C` VCOM / `0x03`/`0x04` voltages / `0x37` option** — confirm OTP/POR defaults suffice, or add the WS writes.
7. **Deep-sleep `0x03`** and the **200ms post-BUSY settle** — confirm low-power entry + stable updates.

See also `DISPLAY-SSD1677-3IN7.md` (panel facts + wiring) and the golden tests in
`dap/epd-ssd167x/tests/golden_spi.rs` which pin §2's [DRV] sequences.
