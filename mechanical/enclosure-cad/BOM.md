# soul-listener — Bill of Materials (BOM)

Authoritative component list for the soul-listener device (e-ink display + enclosure).

BOM conventions (per Cofactr / pcbsync / reversePCB best practice):

- Every row has a unique MPN, quantity, reference designator, supplier + alternates,
  package/lifecycle, and cost. This is enough for a contract manufacturer to buy/kit
  without clarifying questions.
- Regenerate when parts change. This is the "part-level truth" for purchasing,
  assembly, and test.

## Assembly 1 — Display

| Ref | Part | MPN | Qty | Package/Form | Supplier (primary) | Price | Alternates | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| U1 | 3.97″ monochrome e-paper, 800×480, SSD1677, SPI | GDEY0397T81P | 1 | Panel 56.24×96.62×0.92 mm, 24-pin FPC 0.5mm | good-display.com (direct) | ~$15.75–25.29 (3rd-party) | GDEM0397T81P (interchangeable variant); AliExpress, buy-lcd.com, buyepaper.com, microhello.com | 4-gray, 1.5s full / 0.3s partial refresh; FPC folds to back |
| C1 | FPC connector (mating, on carrier PCB) | — | 1 | 24-pin 0.5mm ZIF | (TBD with carrier) | — | — | MOLEX originals recommended (per Good Display guideline); Kapton tape over joint |

## Assembly 2 — Enclosure (3D-printed)

| Ref | Part | MPN | Qty | Material | Supplier | Price | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| — | Front bezel plate | (in-house) | 1 | PETG / PLA, 76×116×2 mm | — | ~$1–3 | Active-area cutout 54.84×89.40, retaining lip 1.5mm |
| — | Box body (walls + cavity) | (in-house) | 1 | PETG / PLA, ~2mm walls | — | ~$3–5 | Internal depth ~25mm for display + folded FPC + battery cavity |
| — | Back cover (screw-on) | (in-house) | 1 | PETG / PLA | — | ~$1–3 | Clearance for folded FPC + connector; opens for battery |
| — | Screws (M2/M2.5 or M3) | — | 4–8 | — | — | ~$1 | Into threaded bosses on box body |

## Assembly 3 — Electronics & battery (TBD — designed but not yet sourced)

| Ref | Part | MPN | Qty | Notes |
| --- | --- | --- | --- | --- |
| — | MCU / driver board | TBD | 1 | Drives SSD1677 via SPI (SPI, RES, D/C, CS, BUSY) |
| — | Battery | TBD | 1 | Cavity sized generically until battery chosen |
| — | Power / regulator | TBD | — | — |
| — | Connectors / wiring | TBD | — | — |

## Assembly 4 — I/O connectors (bottom −Y edge)

PCB-mount connectors on the bottom edge; each drives a matching wall cutout in the
front body (see `enclosure/build_parts.py`). STEP models in `enclosure/vendor/`.

| Ref | Part | MPN | Qty | Package/Form | Supplier (primary) | Price (est.) | Alternates | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| J1 | USB 2.0 Type-C receptacle, 16-pin (charging) | GCT USB4085 | 1 | SMT + TH shell, 8.94×3.16 mm stadium shell | Mouser / Digi-Key (GCT) | ~$0.50–0.90 | Amphenol 12401548E4#2A; many 16-pin USB-C | Centered X=0; stadium wall cutout hugs the shell (~0.2 mm clearance) |
| J2 | 3.5 mm stereo audio jack, PCB mount | CUI SJ1-3523N | 1 | Through-hole, Ø6.0 barrel | Mouser / Digi-Key (CUI Devices) | ~$0.60–1.00 | SJ1-3513N; PJ-320A | X=17; Ø6.3 wall hole + 0.4 mm outer chamfer |
| J3 | microSD card socket, push-push | Hirose DM3AT-SF-PEJM5 | 1 | SMT, 13.85×16.15×1.68 mm | Mouser / Digi-Key (Hirose) | ~$0.90–1.50 | Molex 5031821852; Amphenol 114-00841-68 | X=−16 (left of USB-C); 12×1.3 mm case slot, socket behind inner wall |

## Open items / not yet sourced

- [ ] Confirm official GDEY0397T81P price/stock from Good Display (no official list price; 3rd-party $15.75–25.29, some resellers sold out)
- [ ] Mouser/Digi-Key stock — none found; sourcing is via Good Display direct or 3rd-party marketplaces
- [ ] Carrier PCB + FPC connector choice (MOLEX per Good Display guideline)
- [ ] MCU/driver selection and battery (cavity is generic for now)
