# soul-listener — Enclosure Internals (carve-out) Implementation Plan

> **For agentic workers:** this is a FreeCAD mechanical plan, not a software/TDD plan. Each task's "test" is **geometric verification** run through the MCP bridge — boolean-intersection (clip) volume checks and bounding-box asserts — plus a render, then a commit. Steps use `- [ ]` checkboxes.

**Goal:** Carve the internal mounting features into the existing soul-listener enclosure so the real electronics fit: main PCB space, a user-replaceable battery bay, the Bluetooth-antenna keepout provision, and verified alignment of the bottom-edge connectors and left-edge encoder.

**Architecture:** Additive features in `enclosure/build_parts.py` (the interior `BatteryCavity` void already exists — X ±30.02, Y ±53.71, Z −6.4..+2.08). We add PCB-mount standoffs to the front body, a battery-retention bay accessible through the (already screwed-on) back cover, and reserve an antenna keepout. Verification via the FreeCAD bridge clip-check pattern used throughout this project.

**Tech Stack:** FreeCAD 1.1 Part scripting (Python), the RobustMCPBridge (localhost:9875) for headless build + render + clip checks.

## Global Constraints

- Enclosure outer: **BEZ_W 63.24 × BEZ_L 110.62 mm**, total thickness **12.0 mm** (front face Z=+4.0 → back face Z=−8.0). Walls **WALL 1.6**. Back cover **BACK_T 1.6** (Z −6.4..−8.0).
- Interior cavity: **X ±30.02, Y ±53.71, Z −6.4..+2.08**.
- Display module back face at **Z +2.28** (nothing may intrude above it into the display).
- Existing fixed features: bottom-edge ports on the row **PORT_CZ = −0.85** (USB-C X=+2.45, jack X=+17.67, microSD X=−15.22); left-edge encoder/wheel shaft at **(Y=42, Z=−5.5)**; four corner screw bosses inset 5.5 mm.
- **EU Batteries Regulation Art. 11:** the cell must be **removable/replaceable with common tools** — battery bay opens via the screwed-on back cover; cell is connectorized, never glued.
- **BT antenna keepout** (only relevant if BT is populated): a ~20×44 mm conductor-free zone; on a metal body it implies a plastic window — reserve the location, don't cut it yet.
- Verify every task with clip checks = 0 (no unintended intersections) before commit.

---

## Task 1: Resolve & model the internal layout (PCB plane + battery arrangement)

**The constraint this resolves:** the bottom-edge connectors reference a "PCB plane" (`USB_ORIG_Z`/`JACK_ORIG_Z` = −3.35) so their ports land on PORT_CZ=−0.85. A ~1 mm PCB at Z≈−3.35 leaves only ~2 mm behind it (−4.35..−6.4) for a back-accessible battery → a 2 mm-thick pouch (~1000 mAh). Getting to ~1500 mAh at 12 mm needs the battery spread thin+wide, or a ~+1 mm thickness bump, or the PCB nudged up (bounded by the connector port-to-PCB height). **This task pins those numbers in the model and confirms the depth budget** — it is the decision point (see the note surfaced to the user).

**Files:** Modify `enclosure/build_parts.py` (add an "Internal layout datums" constants block after the port constants, ~line 220).

**Interfaces (produced for later tasks):**
- `PCB_W=57.0, PCB_L=104.0, PCB_T=1.0` — main board envelope.
- `PCB_TOP_Z` — Z of the PCB's front (component) face (chosen so connector ports land on PORT_CZ; default **−2.45**, i.e. port 1.6 mm above PCB).
- `BAT_W, BAT_L, BAT_T` — battery envelope, and `BAT_CX, BAT_CY, BAT_CZ` — its center. Default: thin+wide cell behind the PCB, `BAT_T = PCB_BACK_Z − (BOX_BOT) − 0.4` clearance.
- These are *reference* dimensions (Part::Feature envelopes, hidden) used by Tasks 2–4 and for clip checks; they are not cut from the body.

- [ ] **Step 1: add the datums block** (constants + two hidden reference solids `PcbEnvelope`, `BatteryEnvelope` in `d1`).
- [ ] **Step 2: build headless + clip-check the fit** through the bridge:

```python
# via bridge: open the rebuilt front doc, assert envelopes fit the cavity and clear fixed features
fb = doc.getObject("FrontBodyRaw").Shape   # the solid body
pcb = doc.getObject("PcbEnvelope").Shape
bat = doc.getObject("BatteryEnvelope").Shape
# PCB + battery must sit inside the cavity void (i.e. NOT intersect the solid body walls) and not each other
assert pcb.common(fb).Volume < 1.0            # PCB clears the solid walls/bosses
assert bat.common(fb).Volume < 1.0            # battery clears the solid walls/bosses
assert pcb.common(bat).Volume < 1.0           # PCB and battery do not overlap
assert bat.BoundBox.ZMin > -6.4 and bat.BoundBox.ZMax < 2.28   # within back cover..display
print("BAT_T=%.2f  approx_mAh=%.0f" % (BAT_T, BAT_W*BAT_L*BAT_T/1000.0 * 400/3.7))  # ~400 Wh/L commodity
```

Expected: all asserts pass; printed capacity estimate reported to the user. **If capacity < ~1300 mAh, surface the thickness-vs-capacity tradeoff before proceeding** (accept lower mAh at 12 mm, or bump BOX_D by ~1 mm).
- [ ] **Step 3: render** a mid-plane section (looking along +Y) showing display / PCB / battery / back-cover stack; save `il_section.png`.
- [ ] **Step 4: commit** `git add enclosure/build_parts.py && git commit -m "enclosure: internal layout datums (PCB + battery envelopes)"`.

---

## Task 2: PCB-mount standoffs

**Files:** Modify `enclosure/build_parts.py` (add standoff bosses fused into the front body before the final cut chain).

**Interfaces:** Consumes `PCB_W/L`, `PCB_TOP_Z`, `PCB_BACK_Z`. Produces 4 standoff bosses (Ø ~4 mm posts with Ø2.2 pilot holes) whose top faces sit at `PCB_BACK_Z` at the PCB corners (inset ~3 mm), for M1.6/self-tapping PCB screws.

- [ ] **Step 1:** add four cylinder bosses (fused to `front_body`) rising from the box floor (−6.4) to `PCB_BACK_Z`, at (±(PCB_W/2−3), ±(PCB_L/2−3)); subtract Ø2.2 pilot holes. Keep them out of the antenna-keepout corner (Task 4) and clear of the battery envelope.
- [ ] **Step 2: clip-check** each boss ∩ BatteryEnvelope = 0, ∩ DisplayPocket = 0, ∩ ports = 0; PCB envelope rests on all four boss tops (bboxes touch at `PCB_BACK_Z`).
- [ ] **Step 3: render** the cavity with the PCB envelope seated on the standoffs; save `il_standoffs.png`.
- [ ] **Step 4: commit** `enclosure: PCB-mount standoffs`.

---

## Task 3: Battery bay (retention + back-cover access)

**Files:** Modify `enclosure/build_parts.py` (retention ribs on the front body around the battery envelope; if needed, a shallow locating pocket in the back cover `d2`).

**Interfaces:** Consumes `BAT_*`. Produces low retention ribs/walls hugging the battery envelope (±0.4 mm) so the connectorized cell can't shift, while remaining lift-out-able when the back cover is off.

- [ ] **Step 1:** add thin retention ribs (2–3 short wall segments, ~1 mm tall above the battery seat) around `BatteryEnvelope`; leave one side open for the cell + its wire/connector routing to the PCB.
- [ ] **Step 2: clip-check** ribs ∩ (PcbEnvelope, standoffs, walls) = 0; battery lifts out toward −Z (nothing overhangs it toward the back cover → replaceable).
- [ ] **Step 3: render** the battery bay from the back (cover hidden); save `il_batterybay.png`.
- [ ] **Step 4: commit** `enclosure: battery bay retention (user-replaceable)`.

---

## Task 4: Bluetooth antenna keepout reservation

**Files:** Modify `enclosure/build_parts.py` (a hidden `AntennaKeepout` reference solid + a comment block; no material cut on the wired-only body).

**Interfaces:** Produces a ~20×44×(cavity-depth) reference zone at a board edge away from the battery, marking where the FSC-BT1035 + PCB antenna would sit and where a plastic window would go for a BT build.

- [ ] **Step 1:** add the `AntennaKeepout` reference solid at a chosen edge (e.g. top edge, away from the battery and the encoder), and ensure Tasks 2–3 features do not intrude into it.
- [ ] **Step 2: clip-check** keepout ∩ (standoffs, ribs, battery) = 0.
- [ ] **Step 3:** document (comment) that a metal body needs a plastic insert/window here when BT is populated; **no cut** on the wired product.
- [ ] **Step 4: commit** `enclosure: reserve BT antenna keepout (opt-in)`.

---

## Task 5: Verify connector + encoder alignment against the PCB edge

**Files:** No model change expected; verification-only (bridge script), plus small position tweaks to `build_parts.py`/`build_assembly.py` if a clash is found.

- [ ] **Step 1:** place the real connector/encoder envelopes (from `build_assembly.py`) relative to `PCB_TOP_Z` and clip-check: USB-C/jack/microSD bodies sit on the PCB and their ports register with the wall cutouts (port centers within ±0.3 mm of PORT_CZ); encoder body ∩ PCB and its shaft passes the left-wall hole.
- [ ] **Step 2:** if any port center is off PORT_CZ by >0.3 mm, adjust `PCB_TOP_Z` (Task 1 datum) or the connector Z and re-verify.
- [ ] **Step 3: render** the assembly with PCB + battery in place; save `il_assembly.png`.
- [ ] **Step 4: commit** `enclosure: verify connector/encoder alignment to PCB`.

---

## Task 6: Final review render + rebuild assembly

- [ ] **Step 1:** rebuild front + back + assembly; open in the FreeCAD scene.
- [ ] **Step 2:** render a cutaway (front body hidden) showing display → PCB → battery → back cover; save `il_cutaway.png`; present to the user.
- [ ] **Step 3: commit** any final tidy-ups.

---

## Self-review notes

- **Spec coverage:** covers the spec §7 physical-integration items (PCB size, coplanar battery, connector mounting, encoder, antenna keepout, EU battery removability). Electronics (§3–5) and firmware (§6) are separate future plans.
- **Open decision (Task 1):** battery thickness-vs-capacity at 12 mm — flagged for the user, not silently chosen.
- **No pytest:** verification is geometric (clip volume + bbox) via the bridge, consistent with this project's established workflow.
