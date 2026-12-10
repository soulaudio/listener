# DEV BOM — what to put on a desk to start

Verified **2026-12-06** against every distributor API this repo has credentials for. Produced by `tools/bom-verify.py`, which ships with the Farnell distributor work and is not on `main` yet — until it is, this file is the record of that run. Command: `tools/bom-verify.py dev`.

⚠ **MPN differs** means the vendor answered this query with a different part number. Sometimes that is the vendor's own spelling of the same product; sometimes it is a SUBSTITUTE. Farnell answers `SN74LVC1G3157DCKR` with `FSA3157P6X` — 30,585 in stock and `NO_LONGER_MANUFACTURED` — which without this flag would read as the TI part being well stocked there. Every one of these needs an eye before it is ordered; none of them is automatically wrong.

Every product link below was fetched on 2026-12-06: **22** returned HTTP 206, **52** returned HTTP 403. **403** is the healthy answer from a distributor that declines to render for a non-browser — Digi-Key, TME and Farnell all do — and **206** is Mouser serving the ranged request. Only **404** means the link is wrong, and those are marked in the table.

Status alone is not the test — a **403** is the healthy answer from a distributor that declines to render for a non-browser, and a *wrong* URL answers 403 too. So each link is followed and its DESTINATION judged: a 404, or a landing on a no-results page (which Farnell serves with a 200), counts as dead. **0** of 74 failed that test.

**≈ EUR** converts the qty-1 price at the European Central Bank's daily reference rate for **2026-12-04** (1 EUR = 24.398 CZK, 0.83413 GBP). It is an indication for comparing offers, not a quote — the rate moves daily, and what a distributor actually charges depends on its own rate, VAT and shipping. The original column is the figure the vendor published; the converted one is arithmetic this document did, and is shown separately so the two are never confused.

**min order** is the figure to read before the stock column. A line with 3000 in stock and a minimum order of 3000 is a full reel, not three thousand chances to buy one — and its qty-1 price is blank because there is no such price. Bolded at 100 and above. `supplied as` is the vendor's own wording for the same thing and is localised; the number is the part a check can rely on.

Stock figures are the vendor's own and go stale fastest of anything here — treat them as *was true on the date above*, not as a promise. Prices are qty-1 and carry their currency; totals are deliberately not given, because they would mix currencies and VAT treatments.

| vendor | ships from | EU? |
|---|---|---|
| Transfer Multisort Elektronik | PL | yes |
| Mouser Electronics | DE | yes |
| Digi-Key | NL | yes |
| Farnell (element14) | GB | **import** |

**11 line(s): 11 stocked, 0 carried but at zero, 0 found at no vendor.**

Everything below was probed against all four distributor APIs **before** it was written down, so nothing here is a part number somebody hoped existed. What did not survive that is recorded at the bottom rather than deleted.

This list assumes the **STM32H7A3**, matching `dap/board-h7a3` and the V2 spec — see `MVP-BOM.md` for why that is a decision and not a derivation.

**Not listed, because every desk has them:** a USB micro-B cable for the NUCLEO's on-board ST-LINK, a 3.5 mm headphone or a dummy load for the analogue output, and jumper wire. They are needed; they are not worth an order code.


## 1 — `NUCLEO-H7A3ZI-Q` × 1

*STMicroelectronics*

**Why:** The whole point of this list. Carries the STM32H7A3ZI itself — the exact MCU the firmware is already built for (`embassy-stm32` feature `stm32h7a3zi`), so `cargo run -p board-h7a3` has somewhere to run today rather than after a board spin. On-board ST-LINK/V3E means no separate probe to start, and the ZI package brings out SAI, SDMMC1, QUADSPI and FMC on the Zio headers.

**Substitute — `STM32H7B3I-DK`** · digikey, 58 in stock, 164.73 EUR (≈ 164.73 EUR)

Carries an STM32H7B3LI. The spec lists `STM32H7B3ZIT6` as the MCU's **Alternate**, so this moves the firmware target to a part the requirement already accepts — same family and memory map, more flash. No other board carries an H7A3; the rest of the Nucleo-144 range is a different H7 and a different `embassy-stm32` feature.

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| mouser | stocked | 300 | 1 | 36.02 EUR | 36.02 | — | — | [511-NUCLEO-H7A3ZI-Q](https://cz.mouser.com/en/ProductDetail/STMicroelectronics/NUCLEO-H7A3ZI-Q?qs=%252B6g0mu59x7KVL6wn5Db4%252Bg%3D%3D) |
| farnell | stocked | 286 | 1 | 841.47 CZK | 34.49 | KAŽDÝ | STOCKED | [3297729](https://cz.farnell.com/stmicroelectronics/nucleo-h7a3zi-q/nucleo-144-board-cortex-m7/dp/3297729) |
| digikey | stocked | 235 | 1 | 36.34 EUR | 36.34 | — | Active | [497-NUCLEO-H7A3ZI-Q-ND](https://www.digikey.nl/en/products/detail/stmicroelectronics/NUCLEO-H7A3ZI-Q/11482046) |

## 2 — `STLINK-V3MINIE` × 1

*STMicroelectronics*

**Why:** For the real board, which has SWD pads and no on-board probe. Also the thing to reach for when the NUCLEO's ST-LINK is busy being a VCP. `.cargo/config.toml` already runs `probe-rs run --chip STM32H7A3ZITxQ`.

**Substitute — `STLINK-V3SET`** · mouser, 4088 in stock, 38.26 EUR (≈ 38.26 EUR)

The full modular kit — same probe, more adapters and a case. Buy this instead if you want the breakout; it is not an addition.

**Substitute — `ST-LINK/V2-ISOL`** · farnell, 868 in stock, 1776.58 CZK (≈ 72.82 EUR)

The older V2 with galvanic isolation. Slower, and the one to reach for when the target does not share a ground with the host. **On Farnell**, which the V3MINIE is not.

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| mouser | stocked | 1781 | 1 | 22.65 EUR | 22.65 | — | — | [511-STLINK-V3MINIE](https://cz.mouser.com/en/ProductDetail/STMicroelectronics/STLINK-V3MINIE?qs=MyNHzdoqoQKcLQe5Jawcgw%3D%3D) |
| farnell | stocked | 645 | 1 | 606.54 CZK | 24.86 | KAŽDÝ | STOCKED | [3953430](https://cz.farnell.com/stmicroelectronics/stlink-v3minie/debugger-prog-probe-32bit-arm/dp/3953430) |
| digikey | carried, 0 in stock | 0 | 1 | 22.65 EUR | 22.65 | — | Active | [497-STLINK-V3MINIE-ND](https://www.digikey.nl/en/products/detail/stmicroelectronics/STLINK-V3MINIE/16284301) |
| tme | carried, 0 in stock | 0 | 1 | 25.90 EUR | 25.90 | — | — | [STLINK-V3MINIE](https://www.tme.eu/en/details/stlink-v3minie/) |

## 3 — `MIKROE-924` × 1

*MikroElektronika*

**Why:** microSD on a breakout, because NUCLEO-H7A3ZI-Q has no card slot and `dap/storage-fat32` has nothing to read without one. Wires to SDMMC1 on the Zio header.

> **Not on Farnell, and no equivalent there.** Farnell carries MikroElektronika click boards but not this one; a catalogue search returned development boards, not microSD breakouts. Buy from Mouser (69) or Digi-Key (32).

**Substitute — `MIKROE-335`** · digikey, 24 in stock, 5.33 EUR (≈ 5.33 EUR)

MikroElektronika's SD proto board. **Full-size SD, not microSD** — electrically the same four-wire SDIO, mechanically a different card. Fine for bring-up, wrong for checking the socket this board actually uses.

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| mouser | stocked | 69 | 1 | 16.87 EUR | 16.87 | — | — | [932-MIKROE-924](https://cz.mouser.com/en/ProductDetail/Mikroe/MIKROE-924?qs=0mHCQrogWRKzQFR3rVQlfg%3D%3D) |
| digikey | stocked | 32 | 1 | 16.87 EUR | 16.87 | — | Active | [1471-1303-ND](https://www.digikey.nl/en/products/detail/mikroelektronika/MIKROE-924/4495667) |
| tme | stocked | 1 | 1 | 18.89 EUR | 18.89 | — | — | [MIKROE-924](https://www.tme.eu/en/details/mikroe-924/) |

## 4 — `SDCIT2/8GB` × 2

*Kingston*

**Why:** The card itself. `dap/storage-fat32` has nothing to mount without one, and the breakout above is an empty socket — an omission a reader caught before the first order went out. Industrial pSLC rather than a consumer card on purpose: this is the part that gets power-cut mid-write a thousand times during bring-up, and a consumer card answers that by corrupting quietly. Two, so a suspected bad card can be ruled out in one swap.

> **Not on Farnell — and the class is not either.** Farnell stocks consumer microSD (`SDSQXCG-032G-GN6MA`, 3154; `INMSDH32G10-90U1`, 6331) but nothing industrial. That difference is the reason this line exists, so a consumer card is not a substitute: see the note above about power-cuts mid-write. Digi-Key (1167) or TME (134).

**Substitute — `SFSD016GN1AM1TB-E-CE-23P-STD`** · digikey, 10 in stock, 142.79 EUR (≈ 142.79 EUR)

Swissbit industrial, same pSLC class and the same reason for choosing it. Larger and thinner stock — ten pieces against Kingston's eleven hundred.

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| digikey | stocked | 1167 | 1 | 72.81 EUR | 72.81 | — | Active | [6318-SDCIT2/8GB-ND](https://www.digikey.nl/en/products/detail/kingston-technology/SDCIT2-8GB/28521680) |
| tme | stocked | 134 | 1 | 81.47 EUR | 81.47 | — | — | [SDCIT2/8GB](https://www.tme.eu/en/details/sdcit2/8gb/) |
| mouser | carried, 0 in stock | 0 | 1 | 79.25 EUR | 79.25 | — | New Product | [524-SDCIT2/8GBS](https://cz.mouser.com/en/ProductDetail/Kingston/SDCIT2-8GB?qs=4ASt3YYao0UAxZMw2iCW2Q%3D%3D) |

## 5 — `PA0071` × 2

*Proto Advantage*

**Why:** QFN-40 to DIP-40 adapter, because the CS43131 below is a QFN-40 and the instruction to hand-solder it was previously pointed at nothing. Two, to match the two DAC dice.

> **Not on Farnell.** Farnell does carry Chip Quik adapters — `PA0001C`, SOIC-8 — but no QFN-40 part in any search tried. Digi-Key (25).

**Substitute — `IPC0044`** · digikey, 60 in stock, 11.18 EUR (≈ 11.18 EUR)

QFN-40 to **DIP-44** rather than DIP-40: same 40 pads, a wider carrier. More stock (60 against 25) and more room to land wires.

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| digikey | stocked | 25 | 1 | 9.31 EUR | 9.31 | — | Active | [PA0071-ND](https://www.digikey.nl/en/products/detail/chip-quik-inc/PA0071/5014784) |
| mouser | ⚠ **MPN differs:** `PA-007-1` | 0 | **100** | — | — | — | — | [737-PA-007-1](https://cz.mouser.com/en/ProductDetail/Adam-Tech/PA-007-1?qs=HoCaDK9Nz5fFRkO5MYIoXQ%3D%3D) |

## 6 — `CS43131-CNZ` × 2

*Cirrus Logic*

**Why:** The DAC the V2 spec picks, and the one part of the audio path a NUCLEO cannot stand in for. Two, because the first QFN-40 hand-soldered to a breakout is not usually the one that works. Cirrus' own CDB43131 eval board is carried by none of the four distributors — checked.

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `CS43198-CNZ` | Alternate | mouser | 450 | 16.15 EUR | 16.15 | **no** |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| digikey | stocked | 331 | 1 | 16.44 EUR | 16.44 | — | Active | [598-2473-ND](https://www.digikey.nl/en/products/detail/cirrus-logic-inc/CS43131-CNZ/7388594) |
| mouser | carried, 0 in stock | 0 | **490** | — | — | — | — | [777-CS43131-CNZ](https://cz.mouser.com/en/ProductDetail/Cirrus-Logic/CS43131-CNZ?qs=%252BEew9%252B0nqrDUhBYVE1mW3Q%3D%3D) |

## 7 — `ASV-22.5792MHZ-LR-T` × 1

*ABRACON*

**Why:** The 44.1 kHz MCLK family. Both oscillators are listed because the dual-oscillator design exists precisely so neither rate is resampled, and proving that needs both present.

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `NSC5083D-22.5792M` | Alternate | digikey | 2155 | 2.04 EUR | 2.04 | **no** |
| `CCHD-957-25-22.5792` | Evaluating | digikey | 67 | 29.24 EUR | 29.24 | **no** |
| `KC2016Z22.5792C1KX00` | Evaluating | digikey | 1801 | 1.09 EUR | 1.09 | **no** |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| tme | stocked | 17000 | **1000** | — | — | — | — | [ASV22.5792MHZLRT-0](https://www.tme.eu/en/details/asv22.5792mhzlrt-0/) |
| digikey | stocked | 1319 | 1 | 2.11 EUR | 2.11 | — | Active | [535-ASV-22.5792MHZ-LR-TCT-ND](https://www.digikey.nl/en/products/detail/abracon-llc/ASV-22-5792MHZ-LR-T/15995980) |
| farnell | carried, 0 in stock | 0 | **1000** | — | — | KAŽDÝ (DODÁVÁNO JAKO CELÁ CÍVKA) | STOCKED | [3820551](https://cz.farnell.com/abracon/asv-22-5792mhz-lr-t/oscillator-22-5792mhz-7mmx5-08mm/dp/3820551) |
| mouser | carried, 0 in stock | 0 | 1 | 2.06 EUR | 2.06 | — | — | [815-ASV225792MHZLRT](https://cz.mouser.com/en/ProductDetail/ABRACON/ASV-22.5792MHZ-LR-T?qs=fnpEE5GccuOy%2FTECAxvETg%3D%3D) |

## 8 — `ASV-24.576MHZ-EJ-T` × 1

*ABRACON*

**Why:** The 48 kHz MCLK family.

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `NSC5083D-24.576M` | Alternate | digikey | 2850 | 2.61 EUR | 2.61 | **no** |
| `KC2016Z24.5760C1KX00` | Evaluating | digikey | 1042 | 1.10 EUR | 1.10 | **no** |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| tme | stocked | 10000 | **1000** | — | — | — | — | [ASV24.576MHZEJT-0](https://www.tme.eu/en/details/asv24.576mhzejt-0/) |
| mouser | stocked | 4682 | 1 | 2.00 EUR | 2.00 | — | — | [815-ASV-24.576-EJ-T](https://cz.mouser.com/en/ProductDetail/ABRACON/ASV-24.576MHZ-EJ-T?qs=GgB7MJ%2FTIsRYewXBpNiXkA%3D%3D) |
| digikey | stocked | 4111 | 1 | 2.00 EUR | 2.00 | — | Active | [535-9318-1-ND](https://www.digikey.nl/en/products/detail/abracon-llc/ASV-24-576MHZ-EJ-T/675513) |
| farnell | stocked | 1485 | 1 | 47.67 CZK | 1.95 | KAŽDÝ (DODÁVÁNO NA STŘÍHANÉ PÁSCE) | STOCKED | [1611834](https://cz.farnell.com/abracon/asv-24-576mhz-ej-t/osc-24-576m-15pf-cl-7x5-08mm-smt/dp/1611834) |

## 9 — `SN74LVC1G3157DCKR` × 2

*Texas Instruments*

**Why:** Selects between the two oscillators. Vendored in `hardware/elec/src/parts/` and instantiated by nothing yet — so this is also the part that lets the mux path be tried before it is committed to copper.

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `74LVC1G3157GW` | Alternate | farnell | 112594 | — | — | [112594 in stock](https://cz.farnell.com/nexperia/74lvc1g3157gw-125/ic-2-ch-mux-demux-tssop6/dp/2164883) |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| digikey | stocked | 878421 | 1 | 0.22 EUR | 0.22 | — | Active | [296-14909-1-ND](https://www.digikey.nl/en/products/detail/texas-instruments/SN74LVC1G3157DCKR/562895) |
| mouser | stocked | 433563 | 1 | 0.21 EUR | 0.21 | — | — | [595-SN74LVC1G3157DCK](https://cz.mouser.com/en/ProductDetail/Texas-Instruments/SN74LVC1G3157DCKR?qs=PVVDbbWpW3J21wbz0QWbxg%3D%3D) |
| farnell | ⚠ **MPN differs:** `FSA3157P6X` | 30585 | 5 | — | — | KAŽDÝ (DODÁVÁNO NA STŘÍHANÉ PÁSCE) | NO_LONGER_MANUFACTURED | [1564487](https://cz.farnell.com/onsemi/fsa3157p6x/ic-switch-analog-spdt-sc70-6/dp/1564487) |
| tme | carried, 0 in stock | 0 | 1 | 0.20 EUR | 0.20 | — | — | [SN74LVC1G3157DCKR](https://www.tme.eu/en/details/sn74lvc1g3157dckr/) |

## 10 — `FH12-24S-0.5SH(55)` × 2

*Hirose*

**Why:** The e-ink panel's 24-pin 0.5 mm FPC connector. `dap/eink-ssd1677` is written and has never driven a physical panel; this is the half of that link a distributor sells.

**Substitute — `FH34SRJ-24S-0.5SH(50)`** · mouser, 24756 in stock, 1.28 EUR (≈ 1.28 EUR)

Hirose, 24 positions, 0.5 mm, and a **different series**. Check contact orientation and stack height against the panel's own FPC before ordering: 24-way 0.5 mm names a pitch and a count, not a mating geometry.

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| digikey | stocked | 13644 | 1 | 2.14 EUR | 2.14 | — | Active | [HFJ124CT-ND](https://www.digikey.nl/en/products/detail/hirose-electric-co-ltd/FH12-24S-0-5SH-55/1110322) |
| mouser | stocked | 5591 | 1 | 2.14 EUR | 2.14 | — | — | [798-FH12-24S-0.5SH55](https://cz.mouser.com/en/ProductDetail/Hirose-Connector/FH12-24S-0.5SH55?qs=Ux3WWAnHpjDGmuhYLgxkoQ%3D%3D) |
| tme | stocked | 2236 | 1 | 1.11 EUR | 1.11 | — | — | [FH12-24S-0.5SH-55](https://www.tme.eu/en/details/fh12-24s-0.5sh-55/) |
| farnell | stocked | 1160 | 10 | — | — | KAŽDÝ (DODÁVÁNO NA STŘÍHANÉ PÁSCE) | STOCKED | [1324552](https://cz.farnell.com/hirose-hrs/fh12-24s-0-5sh-55/socket-ffc-fpc-zif-0-5mm-24way/dp/1324552) |
| tme | carried, 0 in stock | 0 | 1 | — | — | — | — | [FH12-24S-0.5SH55](https://www.tme.eu/en/details/fh12-24s-0.5sh55/) |

## 11 — `AKY-LP623255` × 1

*AKYGA BATTERY*

**Why:** The cell the spec picks, for power-path work. TME only, of the four.

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `AKY0107` | Alternate | tme | 2637 | 6.80 EUR | 6.80 | **no** |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| tme | ⚠ **MPN differs:** `AKY0646` | 1174 | 1 | 4.67 EUR | 4.67 | — | — | [AKY-LP623255](https://www.tme.eu/en/details/aky-lp623255/) |

## Looked for, and not listed

Kept rather than deleted: *we checked and it is not sold* is the useful half of the answer, and the next person to want one of these should not have to spend the API calls again.

| candidate | what happened |
|---|---|
| `CDB43131` | Cirrus' own CS43131 evaluation board. **Not carried by any of the four.** The DAC die is listed above instead, to be hand-soldered to a QFN-40 breakout. |
| `GDEM0397T81P` | The e-ink panel the V1 BOM bills. **Not carried by any of the four** — Good Display sells it direct. The FPC connector for it is listed above, which is the half a distributor does sell. |
| `NUCLEO-H743ZI2` | The H743 eval board. Carried, but **0 in stock at all three** that list it — and the MCU decision went to the H7A3 anyway. |
| `X-NUCLEO-SD01` | ST's own microSD expansion. Not carried by any of the four; `MIKROE-924` is listed instead. |
| `BQ25895EVM` | Charger evaluation board for V1's PMIC. Digi-Key only, 8 in stock, and V2 names no PMIC requirement — left out rather than bought on a guess. |
| `STLINK-V3SET` | The fuller probe kit, well stocked at three vendors. Left out only because `STLINK-V3MINIE` does the same job here for less; swap if you want the adapters. |
| `SDSDQAF3-008G-I` | SanDisk industrial 8 GB microSD. Carried by Mouser at **0 in stock**, not carried by the other three. `SDCIT2/8GB` is the stocked equivalent. |
| `SDSQUNR-032G-GN3MN` | A consumer SanDisk card. Not carried by any of the four, and the wrong class of part anyway — see the note on the card above. |
| `PA0070` | The other QFN-40 to DIP-40 adapter from the same maker. Digi-Key, **0 in stock**; `PA0071` is the one that is stocked. |

