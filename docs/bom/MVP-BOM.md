# MVP BOM — the board itself

Verified **2026-12-06** against every distributor API this repo has credentials for. Produced by `tools/bom-verify.py`, which ships with the Farnell distributor work and is not on `main` yet — until it is, this file is the record of that run. Command: `tools/bom-verify.py mvp`.

⚠ **MPN differs** means the vendor answered this query with a different part number. Sometimes that is the vendor's own spelling of the same product; sometimes it is a SUBSTITUTE. Farnell answers `SN74LVC1G3157DCKR` with `FSA3157P6X` — 30,585 in stock and `NO_LONGER_MANUFACTURED` — which without this flag would read as the TI part being well stocked there. Every one of these needs an eye before it is ordered; none of them is automatically wrong.

Every product link below was fetched on 2026-12-06: **15** returned HTTP 206, **41** returned HTTP 403. **403** is the healthy answer from a distributor that declines to render for a non-browser — Digi-Key, TME and Farnell all do — and **206** is Mouser serving the ranged request. Only **404** means the link is wrong, and those are marked in the table.

Status alone is not the test — a **403** is the healthy answer from a distributor that declines to render for a non-browser, and a *wrong* URL answers 403 too. So each link is followed and its DESTINATION judged: a 404, or a landing on a no-results page (which Farnell serves with a 200), counts as dead. **0** of 56 failed that test.

**≈ EUR** converts the qty-1 price at the European Central Bank's daily reference rate for **2026-12-04** (1 EUR = 24.398 CZK, 0.83413 GBP). It is an indication for comparing offers, not a quote — the rate moves daily, and what a distributor actually charges depends on its own rate, VAT and shipping. The original column is the figure the vendor published; the converted one is arithmetic this document did, and is shown separately so the two are never confused.

**min order** is the figure to read before the stock column. A line with 3000 in stock and a minimum order of 3000 is a full reel, not three thousand chances to buy one — and its qty-1 price is blank because there is no such price. Bolded at 100 and above. `supplied as` is the vendor's own wording for the same thing and is localised; the number is the part a check can rely on.

Stock figures are the vendor's own and go stale fastest of anything here — treat them as *was true on the date above*, not as a promise. Prices are qty-1 and carry their currency; totals are deliberately not given, because they would mix currencies and VAT treatments.

| vendor | ships from | EU? |
|---|---|---|
| Transfer Multisort Elektronik | PL | yes |
| Mouser Electronics | DE | yes |
| Digi-Key | NL | yes |
| Farnell (element14) | GB | **import** |

**7 line(s): 6 stocked, 1 carried but at zero, 0 found at no vendor.**

## Read this before ordering: the MCU is the firmware's, not the schematic's

`hardware/elec` bills an **STM32H743ZIT6**. `dap/board-h7a3` builds `embassy-stm32` for **stm32h7a3zi**, and `memory.x` describes the H7A3's memory map. Both are LQFP-144 `ZI` parts and largely pin-compatible, which is exactly why nothing caught the divergence; the clock tree, peripheral set and RAM layout differ.

This BOM bills the **H7A3**, which is also the part `dap/hw-spec`'s V2 requirement picks. Buying against it implies a schematic change — `hardware/elec/design/mcu.py` still names the H743, and that module's 114-entry pin map was authored and cross-checked against the H743's datasheet. Re-verify it before the board is fabricated: a pin map that is right for the wrong part is the most expensive kind of correct.

One concrete consequence either way: `memory.x` declares `RAM : LENGTH = 1024K`. That is the H7A3's AXI SRAM. An H743ZI has **512 KB** there, so on the schematic's part the linker hands out twice the RAM that exists and the failure is a runtime fault, not a link error.


## dac — `CS43131-CNZ`

*Cirrus Logic*

**Requirement:** stereo DAC + headphone amp, I2S slave, both MCLK families, >=120 dB(A) DR

Datasheet: <https://statics.cirrus.com/pubs/proDatasheet/CS43131_DS1155F2.pdf>

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `CS43198-CNZ` | Alternate | mouser | 450 | 16.15 EUR | 16.15 | **no** |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| digikey | stocked | 331 | 1 | 16.44 EUR | 16.44 | — | Active | [598-2473-ND](https://www.digikey.nl/en/products/detail/cirrus-logic-inc/CS43131-CNZ/7388594) |
| mouser | carried, 0 in stock | 0 | **490** | — | — | — | — | [777-CS43131-CNZ](https://cz.mouser.com/en/ProductDetail/Cirrus-Logic/CS43131-CNZ?qs=%252BEew9%252B0nqrDUhBYVE1mW3Q%3D%3D) |

## mclk-osc-44k1 — `ASV-22.5792MHZ-LR-T`

*ABRACON*

**Requirement:** 22.5792 MHz fixed oscillator, operating range covering 3.3 V, low phase noise, SMD

Datasheet: <https://abracon.com/Oscillators/ASV.pdf>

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

## mclk-osc-48k — `ASV-24.576MHZ-EJ-T`

*ABRACON*

**Requirement:** 24.576 MHz fixed oscillator, operating range covering 3.3 V, low phase noise, SMD

Datasheet: <https://abracon.com/Oscillators/ASV.pdf>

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

## mclk-mux — `SN74LVC1G3157DCKR`

*TEXAS INSTRUMENTS*

**Requirement:** 2:1 clock mux, break-before-make, <=50 MHz, single digital select

Datasheet: <https://www.ti.com/lit/ds/symlink/sn74lvc1g3157.pdf?ts=1728540283477&ref_url=https%253A%252F%252Fwww.ti.com%252Fproduct%252FSN74LVC1G3157>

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

## mcu — `STM32H7A3ZIT6`

*STMicroelectronics*

**Requirement:** Cortex-M7 >=250 MHz, >=1 MB contiguous DMA-capable SRAM, SAI, SDMMC, 2 MB flash

**Why this part:** 1.4 MB SRAM total, 280 MHz, no external RAM needed

Datasheet: <https://www.st.com/resource/en/datasheet/stm32h7a3zi.pdf>

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `STM32H7B3ZIT6` | Alternate | — | 0 | — | — | carried, 0 in stock |
| `STM32H7A3IIT6Q` | Evaluating | digikey | 2336 | 17.56 EUR | 17.56 | [50 in stock](https://cz.farnell.com/stmicroelectronics/stm32h7a3iit6q/mcu-32bit-280mhz-lqfp-176/dp/5127491) |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| digikey | carried, 0 in stock | 0 | 1 | 16.18 EUR | 16.18 | — | Active | [497-STM32H7A3ZIT6-ND](https://www.digikey.nl/en/products/detail/stmicroelectronics/STM32H7A3ZIT6/11502699) |
| farnell | carried, 0 in stock | 0 | 1 | 335.62 CZK | 13.76 | KAŽDÝ | STOCKED | [3297728](https://cz.farnell.com/stmicroelectronics/stm32h7a3zit6/arm-cortex-m7-mcu/dp/3297728) |
| mouser | carried, 0 in stock | 0 | 1 | 13.52 EUR | 13.52 | — | — | [511-STM32H7A3ZIT6](https://cz.mouser.com/en/ProductDetail/STMicroelectronics/STM32H7A3ZIT6?qs=xZ%2FP%252Ba9zWqZE%252B9TFQxqASA%3D%3D) |
| tme | carried, 0 in stock | 0 | 1 | 13.11 EUR | 13.11 | — | — | [STM32H7A3ZIT6](https://www.tme.eu/en/details/stm32h7a3zit6/) |

## microsd — `MEM2080-00-128-00-A`

*GCT*

Datasheet: <https://gct.co/files/specs/mem2080-spec.pdf>

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `1140084168` | Alternate | digikey | 75596 | 1.75 EUR | 1.75 | [1500 in stock](https://cz.farnell.com/amphenol-partner-stock/1140084168/memorysim-card/dp/4796635) |
| `10067099-200LF` | Evaluating | digikey | 25805 | 0.86 EUR | 0.86 | carried, 0 in stock |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| mouser | stocked | 13913 | 1 | 1.39 EUR | 1.39 | — | — | [640-MEM2080-0012800A](https://cz.mouser.com/en/ProductDetail/GCT/MEM2080-00-128-00-A?qs=vvQtp7zwQdPJXzpf1SnYug%3D%3D) |
| tme | stocked | 4540 | 1 | 1.28 EUR | 1.28 | — | — | [MEM2080-00-128-00A](https://www.tme.eu/en/details/mem2080-00-128-00a/) |
| digikey | stocked | 2989 | 1 | 1.45 EUR | 1.45 | — | Active | [2073-MEM2080-00-128-00-ACT-ND](https://www.digikey.nl/en/products/detail/gct/MEM2080-00-128-00-A/16681105) |
| farnell | stocked | 1763 | 1 | 36.97 CZK | 1.52 | KAŽDÝ (DODÁVÁNO NA STŘÍHANÉ PÁSCE) | STOCKED | [4058510](https://cz.farnell.com/global-connector-technology/mem2080-00-128-00-a/connector-micro-sd-8pos-push-push/dp/4058510) |

## battery — `AKY-LP623255`

*AKYGA BATTERY*

Datasheet: <https://www.tme.eu/Document/e47080e29ae26da2feed951f4827cf75/AKY0646.pdf>

**Reviewed alternates** — `dap-hw-spec` judged these against the same constraints as the part above. `Rejected` candidates are not shown; they carry a recorded reason for failing.

| alternate | spec says | best stocked at | stock | qty-1 | ≈ EUR | on farnell? |
|---|---|---|---:|---:|---:|---|
| `AKY0107` | Alternate | tme | 2637 | 6.80 EUR | 6.80 | **no** |

| vendor | state | stock | min order | qty-1 | ≈ EUR | supplied as | lifecycle | link |
|---|---|---:|---:|---:|---:|---|---|---|
| tme | ⚠ **MPN differs:** `AKY0646` | 1174 | 1 | 4.67 EUR | 4.67 | — | — | [AKY-LP623255](https://www.tme.eu/en/details/aky-lp623255/) |

