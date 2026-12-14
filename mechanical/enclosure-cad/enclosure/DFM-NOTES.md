# soul-listener enclosure — DFM notes (injection-molding-ready, also CNC / 3D-print)

**Strategy:** one moldable design produced three ways — **3D-print** (resin/FDM) for small-batch/DIY today, **injection molding** (ABS/PC) for volume later, **CNC 6061 aluminum** for a premium variant. These notes target **injection molding** because its rules are the strictest superset; anything moldable also prints and machines. Items marked **[IM]** apply only to injection molding (solid sections are fine for CNC/print).

**First-batch decision (2026-09-06, target < ~50 units):** **do NOT cut an injection-mold tool** — the ~€10 k+ tool only amortizes past ~1,000–2,000 units. First batch = **SLS/MJF nylon or short-run CNC** for shipped units, **FDM/SLA for dev + open-source DIY builders**. Keep the design **IM-ready** (this doc) so scaling to IM later needs no redesign. If a CNC-aluminium skin is used, add a **PC RF-window** over the BT-antenna keepout (aluminium blocks 2.4 GHz). See `docs/research/2026-09-06-bom-validation.md` §3.5.

## Materials
| Method | Material | Notes |
|---|---|---|
| 3D print (now) | SLA resin (tough) or PETG/ABS FDM | no tooling; heat-set brass inserts for the M2 threads |
| Injection molding (volume) | **ABS** (or PC/ABS for toughness, PC for a premium feel) | needs tooling; follow all **[IM]** items below |
| CNC (premium) | **6061-T6 aluminum**, anodized | machined pockets; tap M2 threads directly; no draft needed |

## Wall thickness
- **Nominal wall = 1.6 mm** (side walls `WALL`, back cover `BACK_T`). Good for ABS/PC (recommended 1.5–2.5 mm). **Keep uniform** — the #1 IM rule (uniform walls prevent sink/warp).
- **[IM] ISSUE — thick bezel frame:** the front face/bezel (`BEZ_T = 4.0 mm`) is a **solid 3.5 mm-wide × 4 mm-tall ring** around the window. **4 mm solid is too thick for IM** (sink marks, long cycle, warp). **Fix for IM:** core out the underside of the bezel to a **~1.6–2.0 mm skin** and add support **ribs** back to the walls; keep the visible top skin uniform. *(Solid is fine as-is for CNC alu and 3D print.)*
- No other section exceeds ~1.6 mm except the screw bosses (see below).

## [IM] Draft angles
- Add **1–2° draft** to all faces parallel to the mold-pull direction (the ±Z pull for each half): outer side walls, inner cavity walls, the bezel window walls, boss outer walls, battery-frame walls.
- The bottom-edge **connector cutouts** (USB-C/jack/microSD) and side **wheel/button holes** are on side walls perpendicular to the pull → they need **side-actions/lifters** in the tool, or relocate to a parting-line split. Simplest: put the **parting line at the front/back seam** (the existing front-body ↔ back-cover joint) so those side features form across the parting line where possible; the wheel/button/edge ports likely still need lifters.
- Current model is drawn at **0° draft** (fine for CNC/print). Draft must be added in the production CAD.

## Bosses & ribs
- **Screw bosses** (Ø4 posts, Ø1.6 pilot): **[IM]** a solid Ø4 boss is a thick mass → **core it** (boss wall ≤ 60% of nominal ≈ 1.0 mm around the pilot) and tie it to the side walls with **gusset ribs**. Rib thickness ≤ 60% of the wall it joins (≤ ~1.0 mm), rib height ≤ 3× its thickness, with a 0.5° draft and a root fillet.
- **PCB standoffs** and the **battery-retention frame** walls (1.2 mm): already thin — good; add root fillets + draft **[IM]**.
- **Threads:** do **not** mold threads. Use **heat-set brass inserts** (print/IM) or **tap** the boss (CNC) for the M2 screws. Pilot Ø for a M2 heat-set insert ≈ Ø3.2 (check the insert spec) — widen the current Ø1.6 pilot accordingly for IM/print.

## Fillets / radii
- Add **internal fillets ≥ 0.5 mm** at all wall-to-wall and wall-to-floor junctions (reduces stress + eases flow **[IM]**).
- External hand-contact edges: front + back perimeters already **chamfered 0.8 mm**; vertical corners **filleted R1.5**. Good.

## Tolerances & fits
- **Front-body ↔ back-cover joint:** design a **lip/step joint** (0.1–0.15 mm clearance) so the halves self-locate; screws (4× M2) clamp. Current joint is a flat butt — add a locating lip for production.
- **Connector cutouts:** hug the part with ~0.2 mm clearance (already done for USB-C/jack/microSD). Non-threaded jack barrel needs tight (~0.2 mm) cutout position.
- **Display seat:** 0.3 mm perimeter clearance around the module + the perimeter foam gasket (already modeled).
- **Battery bay:** frame at +0.5–1.0 mm around the cell; **swelling allowance** already in the Z budget (1.1 mm above the cell).
- **[IM] shrinkage:** ABS ~0.5–0.7%, PC ~0.6% — scale tooling accordingly (the CAD stays nominal).

## Gate, ejection, parting line [IM]
- **Parting line:** the front-body ↔ back-cover seam is the natural split; each part molds as its own tool.
- **Gate:** edge-gate each part on a non-cosmetic edge (e.g. the bottom/inside), away from the bezel A-surface; consider a **sub-gate/tunnel** for auto-degating.
- **Ejector pins:** on the inner (B-side) faces — the cavity floor, boss tops, rib zones — never the bezel A-surface.
- **A-surface:** the front bezel face is cosmetic → polish that tool half; texture (e.g. MT-11010) can hide flow/sink on the back cover.

## Cosmetics
- Anodize (CNC alu) or in-mold texture / paint (IM). The e-ink window is a clean rectangular opening; a thin cover lens is optional.

## Checklist before tooling
- [ ] Core the bezel to uniform ~1.8 mm + ribs **[IM]**
- [ ] Add 1–2° draft everywhere; identify lifter/side-action features (edge ports, wheel, button)
- [ ] Core bosses + add gusset ribs; size pilots for heat-set inserts
- [ ] Add internal fillets ≥ 0.5 mm
- [ ] Add a locating lip to the front/back joint
- [ ] Apply shrinkage to the tool; DFM review with the molder
- [ ] (CNC/print variants: none of the [IM] items required — build the solid model as-is)
