# soul-listener — Dev-kit ORDER sheet (cart-verified, ready to buy)

**Date:** 2026-11-22 (carts simulated live to **Czechia** 2026-11-23) · **Buyer:** SK s.r.o. (give VAT ID at checkout) · **Ship to:** CZ · **3 EU orders, zero customs**.
Carts were driven live in the browser set to **Czech Republic** — BerryBase + Mouser confirmed in-cart, Eckstein confirmed addable + CZ-shippable. Prices **incl. VAT** as the cart shows (CZ 21% via OSS for DE shops); invoiced **net** to your VAT ID under reverse-charge.

> ⚠️ **Botland is OUT.** `botland.store` is **B2B-only** (needs a verified business+VAT account — buy box hidden), the **PCM5102 was out of stock**, and **CZ isn't in its shipping zones.** All of Botland's items were re-homed to **BerryBase** (confirmed CZ-orderable). That's why this is now **3 orders, not 4.**

---

## 🛒 Order 1 — BerryBase (DE) → CZ  ·  **confirmed live cart: €47.20 incl** (9 items + €9.90 ship)
VAT auto-flips to CZ 21%; free shipping only ~€200, so this pays the flat €9.90.
- [ ] **1× Adafruit Micro SD SPI/SDIO Breakout** (#4682 — 4-bit SDIO, DAT0–3) — €4.30 — https://www.berrybase.de/en/adafruit-micro-sd-spi-or-sdio-card-breakout-board-3v
- [ ] **1× Waveshare Universal e-Paper Driver HAT** (SPI, FPC→SPI) — €9.80 — https://www.berrybase.de/en/waveshare-universal-epaper-panel-driver-hat-spi-40pin-gpio-3.3-5v  *(⚠️ 3 pcs stock)*
- [ ] **1× I²S DAC/amp — Adafruit MAX98357A** (I²S plumbing stand-in; see note) — €5.90 — https://www.berrybase.de/en/adafruit-i2s-3w-class-d-amplifier-breakout-max98357a
- [ ] **1× EC11 rotary encoder + push + alu knob** (Pimoroni Picade Max) — €8.90 — https://www.berrybase.de/en/pimoroni-picade-max-encoder-drehgeber-mit-druckfunktion-aluminium-drehknopf-ec11-encoder  *(⚠️ 1 pc stock — order promptly)*
- [ ] **1× Breadboard, 830 contacts** — €1.90 — https://www.berrybase.de/en/breadboard-with-830-contacts
- [ ] **1× Jumper set M–M (40-pin)** — €1.60 — https://www.berrybase.de/en/detail/019234a373f3735a823c26e00e82d210
- [ ] **1× Jumper set M–F (40-pin)** — €1.80 — https://www.berrybase.de/en/detail/019234a374ab7125b64e5bb5db9e01ec
- [ ] **1× USB-A↔micro-B cable** (ST-LINK) — €0.90 — https://www.berrybase.de/en/detail/019234a36d4b70828343365758797c34  *(pick the **1.0 m** length variant)*
- [ ] **1× USB-A↔USB-C cable** (user) — €2.20 — https://www.berrybase.de/en/detail/019234a3bb1a70cdb9197daa77327e76  *(pick **1.0 m**)*
- [ ] **~8× individual 6×6 mm tactile switches** (the assortment kit is OOS; singles are in stock ~€0.10) — ≈ €0.80 — search "6x6" on berrybase.de
- [ ] *optional* small **4–8 Ω speaker** for the MAX98357A (so you hear the tone) — ~€1–2

**Subtotal ≈ €47 incl** (€39 net) + €9.90 ship already included in the €47.20.

---

## 🛒 Order 2 — Eckstein (DE) → CZ  ·  **order this FIRST** (~3-week lead)
Normal add-to-cart (not a quote flow); DHL Warenpost Intl ~€9.95.
- [ ] **1× Waveshare 3.97″ e-Paper (G) raw panel** (MPN 31371 — SSD1677, 800×480) — €17.84 incl (€14.99 net) — https://eckstein-shop.de/waveshare-31371-3-97-zoll-e-paper-display-g

**Subtotal ≈ €18 incl + ~€10 ship ≈ €28.**

---

## 🛒 Order 3 — Mouser SK → CZ  ·  in stock, guest checkout, **DDP**
- [ ] **1× NUCLEO-H753ZI** (in-stock swap for the EOL H743ZI2; pin-identical) — €35.79 net — https://www.mouser.sk/en/ProductDetail/STMicroelectronics/NUCLEO-H753ZI

**Subtotal €35.79 net** + shipping: **~€24 FedEx**, but **FREE over ~1,800 Kč (~€72)**. ⇒ either accept ~€24, or pad the cart past €72 (e.g. a spare board / extras) for free DDP shipping.

---

## Totals & notes
- **All-in delivered to CZ ≈ €130–135 incl** (≈ €110 net) across **3 orders**, zero customs (all intra-EU reverse-charge).
  - BerryBase €47 · Eckstein €28 · Mouser €36 + ~€24 ship (or free if padded).
- **DAC caveat:** the in-stock I²S part is the **MAX98357A — a Class-D *speaker amp*, not a line/headphone DAC.** It takes the I²S/SAI stream, so it **proves the SAI→I²S plumbing** (drive a small speaker to hear the tone) — but it's not self-clocking like the PCM5102 and has no 3.5 mm out. If you specifically want **line/headphone out on the bench**, source a **PCM5102 from TME.eu or Mouser** instead (adds a 4th order or rides the Mouser cart). For firmware plumbing, the MAX98357A is enough.
- **Buy order:** Eckstein first (long pole), BerryBase + Mouser when ready.
- **VAT:** give your SK VAT ID; CZ delivery on an SK ID is a standard intra-Community acquisition (reverse-charge) — accountant confirms whether a CZ VAT reg is cleaner.

*Links + carts validated live via Playwright 2026-11-22/23. Botland dropped (B2B-only/OOS/no-CZ). Reference + rationale: `DEV-SUPPLY-EU-CZ-2026-11.md`.*
