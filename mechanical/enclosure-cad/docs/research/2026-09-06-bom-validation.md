# BOM Validation — best-practice review of every part

**Date:** 2026-09-06
**Method:** 5 parallel research agents (one per subsystem), each web-researching current
best practices (2023–2026 datasheets, vendor app notes, teardowns, standards) and validating
our *specific* parts. Verdicts: **GOOD** / **MINOR CONCERN** / **RECONSIDER**.
**Result:** the BOM is fundamentally sound — **most parts are GOOD**. Three items need a
decision, one is compliance-critical, and a handful are spec corrections.

> Sourcing caveat: the shared WebSearch budget was exhausted partway through, so several
> findings lean on primary datasheets fetched directly (ST, Cirrus, NDK, TI, Bourns, Hirose,
> Feasycom, Qualcomm, Apple Rubber). Load-bearing facts were cross-checked; a few are flagged.

---

## 1. Verdict table

| # | Part | Verdict | Headline |
|---|------|---------|----------|
| MCU | STM32H7A3 | **GOOD** (1 caveat) | Right for low-power local decode; **no embedded USB HS PHY** |
| microSD | Hirose DM3AT + 4-bit SDMMC | **GOOD** | Industry-standard; correct interface |
| Filesystem | FAT32-first, exFAT swappable | **GOOD** | Correct patent posture; >32 GB SDXC needs reformat |
| USB-C | GCT USB4085 + 2×5.1 kΩ Rd + TVS, no-PD | **GOOD** | Connector/Rd/ESD/no-PD all correct… |
| USB speed | "USB HS" via H7A3 | **RECONSIDER** | H7A3 can't do 480 Mbps without an external PHY |
| DAC+amp | Cirrus CS43131 | **GOOD** | Best-practice SE part; **regulate rail to ~3.3 V**, prefer QFN |
| Clocks | 2× NDK NZ2520SDA, GPIO-muxed | **GOOD** | Correct topology; needs firmware sequencing + termination |
| Jack | SJ1-3523N (3.5 mm SE) | **GOOD** (minor) | Star-ground sleeve; consider gold **-NG** |
| Charger | TI BQ21080 (+BQ25185 fallback) | **GOOD** | Active part, ~0.5 C, thermal-reg |
| Gauge | MAX17048 | **GOOD** (minor) | Fine for an icon; MAX17262 if you want a believable % |
| Digital rail | TLV62569-class buck | **GOOD** | Correct; watch coil-whine (forced-PWM during playback) |
| Analog rails | TPS7A20 + LT3045 | **GOOD** | Near-optimal; mind LT3045 dropout/IQ (feed from battery, gate to playback) |
| Battery | 1S Li-Po ~1585 mAh, **glued** + JST | **RECONSIDER** | JST right; **permanent glue fails the 2027 EU rule** |
| Encoder | mechanical EC11-class, right-angle/daughterboard | **MINOR → RECONSIDER** | Durability real; **magnetic (MT6701) solves 3 problems at once** |
| Side switch | tactile SMD dome, ~2–4 N | **GOOD** | Use a **sealed side-actuated** tactile (C&K KSC4V2) |
| Display | SSD1677 + GDEY0397T81P | **GOOD** | Correct; panel is **800×480** (not ~400×300); no external PMIC |
| Bluetooth | Feasycom FSC-BT1035 (QCC3056) | **GOOD** | Module correct; **lead with aptX Adaptive**; no LE Audio |
| Enclosure | IM-ready, small batch | **GOOD** strategy | **Don't IM the first batch** — CNC/cast/extrude; PC or Al+PC window |
| Seals | wheel shaft O-ring + button piston O-ring | **MINOR CONCERN** | Button → **silicone boot**; wheel → magnetic sidesteps it; claim **IPX4** |

---

## 2. Action items (prioritized)

### A. Decisions for the user (interlinked — see §3.1 / §3.4)
1. **USB HS PHY gap.** The H7A3's OTG_HS is ULPI-only for HS (on-chip PHY is Full-Speed only).
   As specified, USB = **Full-Speed (12 Mbps)** → USB-DAC capped at **24/96 + DSD64**, MSC ~1 MB/s.
   *Local SD→DAC playback is full hi-res regardless.* Options:
   - **(a)** add an external **ULPI HS PHY** (USB3340 / TUSB1210, ~$1–2, only powered while USB is plugged) → true 480 Mbps, keep the H7A3;
   - **(b)** switch MCU to **STM32U5F9/G9** — embedded HS PHY + **better battery** + more SRAM (M33@160; slightly less DSP headroom);
   - **(c)** accept Full-Speed and **drop the hi-res-USB-DAC claim** (local playback still full hi-res).
2. **Encoder → contactless magnetic in v1?** *Two independent agents converged on this.* A magnetic
   encoder (**MT6701**: 14-bit, quadrature ABZ, built-in axial-push) sensed at the horizontal
   shaft end **simultaneously** fixes: (i) the ~15–30 k-cycle wear life of a mechanical EC11,
   (ii) the sealing problem (nothing penetrates the wall → trivially splash/water-safe, no seal
   friction), and (iii) the right-angle-mounting headache. Needs a diametric end-magnet + a
   separate tactile dome for the click + an optional detent plate for tactile feel.
3. **Enclosure first-batch process** — confirm CNC / urethane-cast / aluminium-extrusion for the
   first (crowdfunding-scale) batch, reserving injection-mold tooling for higher volume. Material:
   **PC** (or **aluminium frame + PC RF-window**), not glass-filled nylon for the visible skin.

### B. Compliance-critical (apply)
4. **Battery retention.** The JST connector is correct, but a **permanent adhesive that needs heat
   or solvent to remove violates the EU Batteries Reg (2023/1542) user-replaceability rule (2027).**
   → use **stretch-release pull-tabs** (3M Command-style) or a **mechanical foam-pad + bracket**;
   put the **protection circuit (PCM) on the cell side** of a **keyed** JST (PH 2.0); budget
   **~8–10 % swelling clearance**; plan **spare cells for ≥5 years**. Cell certified to **IEC 62133-2 + UN 38.3**.

### C. Spec corrections (apply — not decisions)
5. **CS43131 supply:** don't feed raw 1S Li-Po (its rail tops out ~3.6 V) — regulate to **~3.3 V**,
   let the internal 1.8 V LDO make the core; prefer the **40-QFN** over WLCSP for EU assembly.
6. **e-ink panel is 800×480** (235 PPI), not ~400×300 — update UI text/assumptions.
7. **Button seal → silicone boot** (or bonded gasket) rather than a piston O-ring (less friction,
   better feel/wear/seal). If the wheel stays mechanical, use an **X-ring/quad-ring + labyrinth**,
   internally lubricated, ~0.002″ squeeze, zero ID stretch — *magnetic encoder removes this entirely*.
8. **IP claim:** the **jack, USB-C, and microSD openings set the real ceiling** — target/claim
   **splash-resistant (design-for-IPX4)**, not an immersion rating; gasket the main seam + ports.
9. **Bluetooth codec:** market/target **aptX Adaptive** (the QCC3056 supports it) rather than aptX
   HD; consider enabling **AAC source** (small royalty) for Apple-headphone users; note **no LE
   Audio/Auracast** on QCC3056 (**QCC3086** is the near-drop-in if that future-proofing is wanted).
10. **Clock discipline:** the dual-XO GPIO-mux is safe *because* standby = Hi-Z; firmware must
    **break-before-make + mute/stop across the ≥4 ms restart**; add **~22–33 Ω series termination**
    on the shared MCLK; don't quote "43 fs" (that's the 49 MHz figure — our clocks are ~100 fs, still excellent).
11. **Storage UX:** >32 GB SDXC cards ship exFAT and Windows won't *create* >32 GB FAT32 — ship
    clear "reformat to FAT32" guidance / an in-device formatter, or prioritise the exFAT layer.

### D. Optional upgrades
- **MAX17262** gauge (hybrid coulomb+voltage, integrated Rsense, lower IQ) for a believable % vs a coarse icon.
- **SJ1-3523NG** (gold contacts) for insertion-cycle longevity.
- **C&K KSC4V2** (IP67 side-actuated SMD tactile) as the specific side-switch part.

---

## 3. Detailed findings by subsystem

### 3.1 Compute / storage / USB
- **STM32H7A3 — GOOD.** 120 µA/MHz (vs 275 on H743) → the ~2× battery rationale is real; 280 MHz
  is ample for lossless (DSD is passed through as DoP, not decoded). **2× SAI** confirmed (+SPDIFRX).
  **~1.4 MB SRAM** (~1 MB contiguous) is a standout — trivially covers FLAC/ALAC + DoP + a ~50–100 KB
  1-bpp framebuffer. **2 MB internal flash** covers Rust+Embassy + decoders + FatFs + USB + fonts
  (OCTOSPI available if album-art caches grow). **Caveat:** OTG_HS is **ULPI-only for HS** — no
  embedded HS PHY. → see Action 1.
- **microSD DM3AT — GOOD.** Push-push, 10 k cycles, triple-capture/anti-flyout, reverse-insertion
  protection, 1.68 mm. **4-bit SDMMC** correct (~12–25 MB/s vs ~1.1 MB/s needed). 
- **FAT32-first — GOOD.** FatFs (BSD-like) treats exFAT as a compile-time option flagged for MS
  licensing; swappable FS layer is the right architecture. UX note: >32 GB SDXC → reformat (Action 11).
- **USB-C — GOOD** (connector/Rd/TVS/no-PD). Dual 5.1 kΩ Rd correct for a sink; low-cap (≤1 pF) TVS
  at the connector; 90 Ω matched D+/D−; skipping PD fine at ≤1.5 A on Type-C default current.
  **But** the "USB HS" claim needs the PHY fix (Action 1).

### 3.2 Audio (DAC / clocks / jack)
- **CS43131 — GOOD.** Reference-class single-chip ground-centered Class-H SE DAC+amp; 130 dB(A),
  384k/32b, DSD256+DoP. ~30 mW/32 Ω is ample for IEMs/efficient cans, **marginal for planars &
  250–600 Ω dynamics** (accepted SE trade). **Regulate rail to ~3.3 V** (not raw 4.2 V), **prefer
  QFN**, carry buffer stock (Cirrus supply lumpy).
- **NDK dual-XO — GOOD.** Per-family XO with no PLL in the audio path is textbook. GPIO-mux legit
  because standby = **Hi-Z** (no bus fight). Needs break-before-make + mute across ≥4 ms + series
  termination (Action 10). SAI1 slave from the XO keeps MCU PLL jitter off the conversion clock.
- **SJ1-3523N — GOOD (minor).** Non-switched (relies on CS43131 impedance detect); **star-ground the
  sleeve to DAC HP ground** (ground-centered output makes the sleeve a true reference); consider gold **-NG**.

### 3.3 Power
- **BQ21080 — GOOD.** Active, power-path (plays while charging), ~0.5 C into ~1585 mAh, TREG/TSHUT.
  I²C config is safety-critical firmware (POR defaults are safe); **BQ25185** pin-strap is a good fail-safe hedge.
- **MAX17048 — GOOD (minor).** Voltage-only gauge is fine for a bar icon, jumpy under load / at the
  extremes. **MAX17262** (ModelGauge m5, integrated Rsense, ~5 µA IQ) if you want a trustworthy %.
- **Digital buck — GOOD.** Buck (not LDO) correct for the bursty digital rail; watch light-load
  **coil whine** (shielded inductor / forced-PWM during playback); keep switching away from audio.
- **TPS7A20 + LT3045 — GOOD.** Textbook ultra-low-noise post-regulation. LT3045 (0.8 µVRMS) on AVDD,
  but ~2.2 mA IQ → **feed from battery** (needs ~260 mV+ dropout), set AVDD ≤ ~3.0 V, **gate to playback**.
  TPS7A20 (low-IQ) everywhere else. TPS7A47 correctly *not* chosen (battery-unfriendly).
- **Battery — RECONSIDER retention.** Cell + JST right; **permanent glue is the compliance risk** (Action 4).

### 3.4 Controls / display
- **Encoder — MINOR → RECONSIDER.** Mechanical EC11-class right-angle/daughterboard works for v1
  (mainstream PEC11R/EC11 + push, socketed), but durability (~15–30 k cycles, IP40, wiper
  oxidation) is a real limit for a *primary* control. **Magnetic (MT6701) is the convergent
  best-practice answer** — and facing its sensor at the horizontal shaft end removes the right-angle
  problem too. Needs diametric end-magnet + separate dome for click + optional detent plate (firmware
  detents alone feel mushy). → Action 2.
- **Side switch — GOOD.** 2–4 N right for a flush button; use a **sealed side-actuated SMD tactile
  (C&K KSC4V2, IP67)**; seal the plunger bore separately; watch plunger-travel vs dome-stroke so the cap bottoms the dome.
- **Display SSD1677 + GDEY0397T81P — GOOD.** Current, correct; on-chip booster (no TPS65186 needed
  at this size). Partial-refresh-per-update + periodic full refresh + BUSY-gating = best practice.
  **Panel is 800×480 / 235 PPI** (Action 6); batch a scroll step into one partial region.

### 3.5 Wireless / enclosure / seals
- **FSC-BT1035 (QCC3056) — GOOD.** Pre-certified module over bare chip is unambiguously correct
  (inherits modular RF approvals; avoids Qualcomm NDA ADK). PCB antenna + plastic RF window correct
  (metal case kills 2.4 GHz; keepout generous). **Lead with aptX Adaptive**; consider **AAC source**;
  **no LE Audio/Auracast** (QCC3086 if wanted); LDAC unavailable on Qualcomm (SBC fallback, fine).
- **Enclosure — GOOD strategy, process caveat.** IM-ready discipline (draft, uniform walls, no
  undercuts, bosses/ribs) is right and avoids a costly moldability retrofit. **Don't cut an IM tool
  for the first batch** — CNC (Al for premium, or PC), urethane/vacuum casting (~10–100 off), or
  **aluminium extrusion + CNC'd faces** (great for a slim rectangular body) until volume crosses
  ~a few hundred–1,000 units. Skin material: **PC** or **Al frame + PC window**; add bead-blast/soft-touch to avoid "cheap gloss."
- **Seals — MINOR CONCERN.** Splash (IPX4) is realistic; the round O-ring on a daily-twisted shaft
  is the worst option for feel/wear → **magnetic encoder (no penetration)** or grease-labyrinth;
  **button → silicone boot** not a piston O-ring; **jack/USB-C/SD openings set the real IP ceiling**.
  Gland rules: static face 15–25 %, radial 22–32 %, dynamic 10–18 %, gland fill 60–85 %.

---

## 4. Key sources (per subsystem, primary first)
- **Compute/USB:** ST STM32H7A3 (st.com / Mouser DS12923), Hirose DM3AT (CL0609-0031), FatFs (elm-chan), Infineon CC-termination KB, Semtech USB-C TVS app note.
- **Audio:** Cirrus CS43131 datasheet, NDK NZ2520SDA datasheet (NDKT02-00008), Analog Devices DAC-jitter article, Same Sky SJ1-3523N(G).
- **Power:** TI BQ21080/BQ25185, ADI MAX17262 + MAX17048, TI TPS7A20 + buck app notes, ADI LT3045, EU battery-removability (Exponent/Intertek), Battery University BU-304b.
- **Controls/display:** Bourns PEC11R, Alps EC11E, ams AS5600, MT6701 refs, C&K KSC4V2, Solomon Systech SSD1677, Good Display GDEY0397T81P, GxEPD2.
- **Wireless/enclosure/seals:** Feasycom FSC-BT1035, Qualcomm QCC30xx product brief, TI AN058 antenna keepout, Xometry IM cost + PC molding, Apple Rubber rotary-seal guide, Global O-Ring gland design, DSM&T IP-rating chart.
