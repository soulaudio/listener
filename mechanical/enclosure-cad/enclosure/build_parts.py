# soul-listener enclosure — build separate parts (naming-standardized)
#
# NAMING CONVENTION (see AGENTS.md / NAMING.md):
#   - Files:        soul-listener-<part>.FCStd  (front / back / display-GDEY0397T81P / assembly)
#   - Documents:    snake_case = file base with dashes->underscores (soul_listener_front, ...)
#   - Part objects: PascalCase descriptive (FrontBody, BackCover, Screw0..3)
#   - Tool/builder  objects: PascalCase, named by role (ActiveAreaCut, DisplayPocket, ...)
#
# Best practice: each part in its OWN file (bottom-up), assembled via App::Link.

import os
import sys

import FreeCAD as App  # type: ignore  (runtime module provided by FreeCAD's bundled python)
import Part as P  # type: ignore  (runtime module provided by FreeCAD's bundled python)
from FreeCAD import (
    Base,  # type: ignore  (runtime module provided by FreeCAD's bundled python)
)

PARTS_DIR = "D:/dev/soulaudio/parts"
sys.path.insert(0, "D:/dev/soulaudio/soul-listener/enclosure")
import screw_model as screwm


def save_doc(doc, path):
    """FreeCAD's zip writer intermittently trips a Windows sharing/AV lock on the
    multi-BREP write; on failure, save to system temp then copy the bytes into place."""
    try:
        doc.saveAs(path)
    except Exception as _e:
        import shutil
        import tempfile
        _tmp = os.path.join(tempfile.gettempdir(), os.path.basename(path))
        doc.saveAs(_tmp)
        shutil.copyfile(_tmp, path)
        print("saved via temp fallback:", os.path.basename(path))

# ---- Display (GDEY0397T81P) dimensions ----
DISP_W = 56.24
DISP_L = 96.62
DISP_T = 0.92
ACT_W = 51.84
ACT_L = 86.40

# ---- Enclosure ----
# Front bezel rim width around the display — a visible picture-frame band so the
# front reads as a proper bezel face, not just walls. Frame the display window.
BEZ_BORDER = 3.5
# Active-area center relative to the MODULE frame center. The GDEY module's bezel
# is asymmetric (7.72mm at the FPC edge vs 2.5 top / 1.9 / 2.5): the e-ink active
# area sits at +0.30 X, +2.61 Y from the frame center (frame coords, Y- = FPC edge).
# The front window is cut at the FRAME center; the module is mounted in the
# assembly so its active area lands on that center -> offset the module seat by -ACT.
ACT_CX = 0.30
ACT_CY = 2.61
BEZ_W = DISP_W + 2 * BEZ_BORDER
# Box length: module 96.62 + symmetric border + room for the FPC-side cable tail,
# which protrudes ~1.9mm past the module edge at the connector end (see seat below).
CABLE_RELIEF = 7.0
BEZ_L = DISP_L + 2 * BEZ_BORDER + CABLE_RELIEF
WALL = 1.6
BEZ_T = 4.0  # solid front face (top surface) height
BOX_D = 6.4  # box depth under the front face; + 1.6 back cover = 12.0mm total (user: ~12mm)
SHELF_T = 1.2
SCREW_LEN = 5.0
CUT_W = ACT_W
CUT_L = ACT_L
BACK_T = 1.6  # back cover plate thickness

BEZ_TOP = BEZ_T
BEZ_BOT = 0.0
DISP_BACK = BEZ_TOP - DISP_T
BOX_TOP = 0.0
BOX_BOT = -BOX_D


def cbox(doc, name, lx, ly, lz, cx, cy, cz):
    o = doc.addObject("Part::Box", name)
    o.Length = lx
    o.Width = ly
    o.Height = lz
    o.Placement = Base.Placement(
        Base.Vector(cx - lx / 2.0, cy - ly / 2.0, cz - lz / 2.0), Base.Rotation()
    )
    return o


# GUI-safe helpers: ViewObjects only exist when FreeCAD runs with a GUI
# (GuiUp). When run headless (e.g. FreeCAD's python.exe directly), skip them.
def _gui() -> bool:
    try:
        return bool(App.GuiUp)
    except Exception:
        return False


def set_color(obj, rgb):
    if _gui() and obj.ViewObject is not None:
        obj.ViewObject.ShapeColor = rgb


def set_visible(obj, v):
    if _gui() and obj.ViewObject is not None:
        obj.ViewObject.Visibility = v


# ============================================================
# PART 1 — front (soul-listener-front.FCStd)
# ============================================================
d1 = App.newDocument("soul_listener_front")

box = cbox(
    d1, "BodyBox", BEZ_W, BEZ_L, BEZ_TOP - BOX_BOT, 0, 0, (BEZ_TOP + BOX_BOT) / 2.0
)

# --- Picture-frame front ---
# The top face of the box is a SOLID bezel. The visible frame ring around the
# screen is symmetric: window centered on the box, module mounted so its ACTIVE
# AREA (the screen) lands on that center. Module frame center offset:
MOUNT_X = -ACT_CX   # module frame center (active area is +ACT off frame center)
MOUNT_Y = -ACT_CY

RECESS = 0.8          # how far the screen sits below the top face
DISP_FRONT = BEZ_TOP - RECESS   # Z of the display front face
DISP_BACKZ = DISP_FRONT - DISP_T

# Window: active-area opening through the top face, centered on the box so the
# picture-frame ring is symmetric. Cut deep enough to expose the screen plane.
active = cbox(
    d1, "ActiveAreaCut", CUT_W, CUT_L, RECESS + 0.4, 0, 0, BEZ_TOP - (RECESS + 0.4) / 2.0
)

# Display seat: pocket behind the face, sized to the module + cable-tail relief
# (module Y- edge has the FPC; tail sticks out ~1.9mm). Offset so the module,
# mounted with its active area at the window center, fits without clipping.
_seat_top = DISP_FRONT + 0.1
_seat_h = DISP_T + 0.6
disp_pocket = cbox(
    d1, "DisplayPocket", DISP_W + 0.6, DISP_L + 5.0, _seat_h, MOUNT_X, MOUNT_Y,
    _seat_top - _seat_h / 2.0,
)

# Interior void BELOW the seat only (folded FPC + battery). Its top is under the
# display back so the face + seat above stay solid. Cavity stays centered on the
# box (full interior width); only the module-sized seat above follows the mount.
_void_top = DISP_BACKZ - 0.2
cav_w = BEZ_W - 2 * WALL
cav_l = BEZ_L - 2 * WALL
cavity = cbox(
    d1, "BatteryCavity", cav_w, cav_l, _void_top - BOX_BOT, 0, 0,
    (_void_top + BOX_BOT) / 2.0,
)
# --- USB-C (GCT USB4085) opening, bottom -Y wall, CENTERED (X=0) ---
# 16-pin USB 2.0 Type-C charging receptacle. The front shell is a STADIUM (pill):
# measured from the STEP at the wall plane it is 8.94 wide x 3.16 tall with FULLY
# rounded ends (end radius = 3.16/2 = 1.58), centred at device (X=0, Z=-1.48) and
# running flush through the 1.6mm wall. A rounded-RECTANGLE cutout left gaps at the
# ends (its corners were squarer than the pill), so the opening is a matching
# STADIUM that hugs the shell with a uniform ~0.2mm clearance all round: box
# filleted with R = H/2 on its 4 through-wall edges = a true stadium.
USB_ORIG_Z = -3.35   # same PCB plane as the jack
_wall_y = -BEZ_L / 2.0  # -Y outer wall face
# --- Shared port layout (symmetric row on the -Y face) ---
# All three openings share ONE vertical centerline PORT_CZ so they form a single
# aligned, level row. It is set by the JACK: its barrel is 2.5mm above the board
# and the jack body already nearly touches the back cover, so this is the lowest a
# row that includes the (tall) jack can sit -> USB-C and microSD rise to meet it.
# Horizontally: spaced for EQUAL visual gaps (~7mm) between the three openings with
# the cluster centred on X=0. The openings differ in width (microSD slot 12, USB-C
# 9.34, jack chamfer 7.1), so equal gaps make the centres slightly asymmetric —
# USB-C lands ~+2.4 of dead-centre so both the gaps AND the edge margins stay even.
PORT_CZ = -0.85
USB_X = 2.45      # USB-C opening centre
USB_CUT_W = 9.34     # shell 8.94 + 0.40 (0.20 / side)
USB_CUT_H = 3.56     # shell 3.16 + 0.40 (0.20 / side)
USB_CUT_R = USB_CUT_H / 2.0 - 0.02   # ~1.76 -> near-full stadium ends (matches shell);
#   NOTE: exactly H/2 makes the two end fillets tangent at a point -> OCC makeFillet
#   throws StdFail_NotDone, so back off 0.02mm (leaves ~0.04mm flats, invisible).
# Build a stadium cutter: box filleted on its 4 Y-parallel (through-wall) edges
# with R = H/2 (ends become semicircles), then positioned at the wall.
usb_blank = P.makeBox(USB_CUT_W, 2.6, USB_CUT_H)  # x,y,z; y = through wall
usb_blank.translate(Base.Vector(-USB_CUT_W / 2.0, -1.3, -USB_CUT_H / 2.0))  # center at origin
_ue = []
for _e in usb_blank.Edges:
    _p1, _p2 = _e.Vertexes[0].Point, _e.Vertexes[1].Point
    if abs(_p1.y - _p2.y) > 1.0:  # Y-parallel edges are the 4 long corner edges
        _ue.append(_e)
usb_rounded = usb_blank.makeFillet(USB_CUT_R, _ue)
usb_rounded.translate(Base.Vector(USB_X, _wall_y + 0.8, PORT_CZ))
usb_cut = d1.addObject("Part::Feature", "UsbCWallHoleRounded")
usb_cut.Shape = usb_rounded

# --- 3.5mm audio jack barrel opening (bottom -Y wall) ---
# CUI SJ1-3523N stereo jack (see build_assembly): barrel OD 6.0, axis ALONG Y
# through the -Y wall (wall thickness 1.6 in Y from -55.31 to -53.71). The barrel
# runs flush to the outer face, so the hole should HUG it: Ø6.3 (r3.15) = 0.15mm
# radial clearance (was Ø6.6/0.30, which read as a loose recessed ring). Axis
# parallel to Y at the barrel center (X=17, Z=jack origin z + 2.5). X=17 keeps
# clear of the module FPC (X -6..6), the screw bosses (X>=27.4) and USB-C (X~0)/SD.
JACK_X = 17.67     # equal ~7mm gap from USB-C (see port layout note above)
JACK_ORIG_Z = -3.35   # model z=0 = PCB plane; body top (5.5) = 2.15 < module back
JACK_Z = JACK_ORIG_Z + 2.5   # barrel axis height = -0.85 == PORT_CZ (sets the row)
# Barrel through-hole (Ø6.3) FUSED with a 0.4mm 45° outer chamfer, so the mouth is
# crisp: a plain bore edge read as a loose recessed ring. Built directly in device
# coords with Y-axis primitives (base at the outer wall face). The chamfer flares
# the mouth from Ø6.3 (0.4 deep) to Ø7.1 at the outer face.
_jbore = P.makeCylinder(3.15, 4.0, Base.Vector(JACK_X, _wall_y - 1.0, JACK_Z), Base.Vector(0, 1, 0))
_jcham = P.makeCone(3.55, 3.15, 0.4, Base.Vector(JACK_X, _wall_y, JACK_Z), Base.Vector(0, 1, 0))
jack_cyl = d1.addObject("Part::Feature", "JackBarrelHole")
jack_cyl.Shape = _jbore.fuse(_jcham)

# --- microSD card slot (Hirose DM3AT-SF-PEJM5, push-push), -Y wall, LEFT of USB-C ---
# The socket is 13.85 wide but the CARD is only ~11 wide, so unlike the plug-in
# USB-C/jack this is a clean CASE SLOT sized for the card: the socket sits just
# behind the inner wall (see build_assembly) and only the card passes through.
# Stadium slot (matches a real microSD slot), centered on the card channel.
SD_X = -15.22           # equal ~7mm gap from USB-C (see port layout note above)
SD_SLOT_W = 12.0        # microSD card 11.0 wide + ~1.0 clearance
SD_SLOT_H = 1.3         # card 1.0 thick + clearance, matched to the card channel
SD_SLOT_R = SD_SLOT_H / 2.0 - 0.02   # stadium ends (see USB note re: exact H/2)
# Slot on the shared row (PORT_CZ); the socket is placed in build_assembly so its
# card channel lands on PORT_CZ (channel is a void at socket-model z 0.5..1.4).
SD_Z = PORT_CZ
sd_blank = P.makeBox(SD_SLOT_W, 2.6, SD_SLOT_H)  # x,y,z; y = through wall
sd_blank.translate(Base.Vector(-SD_SLOT_W / 2.0, -1.3, -SD_SLOT_H / 2.0))
_sde = []
for _e in sd_blank.Edges:
    _p1, _p2 = _e.Vertexes[0].Point, _e.Vertexes[1].Point
    if abs(_p1.y - _p2.y) > 1.0:  # Y-parallel (through-wall) edges
        _sde.append(_e)
sd_rounded = sd_blank.makeFillet(SD_SLOT_R, _sde)
sd_rounded.translate(Base.Vector(SD_X, _wall_y + 0.8, SD_Z))
sd_cut = d1.addObject("Part::Feature", "SdCardSlot")
sd_cut.Shape = sd_rounded

# --- Scroll WHEEL (Light Phone III style): knurled dial CRADLED in a ramped housing ---
# Per the actual Light Phone III (studied from product photos): the knurled dial is
# TWISTED (axis out the -X side) and sits in a rounded HOUSING BOSS that ramps smoothly
# up from the flat side wall and cradles the wheel above/below; the knurled rim
# protrudes only modestly (it does NOT overreach as a bare disc). The housing + slot +
# shaft hole are added as a POST step on the finished front body (see below); here we
# only fix the wheel's centre. Centred on the side-wall height (not dropped to the
# back) to match the LP3.
WHEEL_CY = -8.0           # dial centre ~47mm from the bottom edge = comfortable one-handed
                          # thumb-reach band (see research doc); clear of the corner bosses
WHEEL_CZ = -2.0           # centred on the visible side band
WHEEL_R = 5.0             # dial radius (Ø10) — meets 9.2/9.6mm thumb-target min (see research doc)
WHEEL_THK = 2.0          # dial thickness along X
_left_wall_x = -BEZ_W / 2.0        # -X outer wall face (-31.62)

# --- Side BUTTON on the RIGHT (+X) edge, symmetrical to the wheel ---
# A modern FLUSH, color-matched push button (power / play-pause) mirrors the scroll
# wheel across the device centreline: same Y, on the +X wall. The cap seats in a shallow
# POCKET with a tight uniform seam (~0.2mm), sits ~0.25mm proud (near-flush) with a
# chamfered edge; a stem passes a through-hole to a side tactile switch on the PCB arm.
BTN_CY = WHEEL_CY          # same height along the edge as the wheel
BTN_CZ = -1.2              # centred on the side-wall height (clean, pressable)
_right_wall_x = BEZ_W / 2.0        # +X outer wall (+31.62)
_bpocketR = 3.6                     # Ø7.2 pocket -> ~0.2mm seam around the Ø6.8 cap
_bpocket_depth = 1.25
_bpocket = P.makeCylinder(_bpocketR, _bpocket_depth + 0.1, Base.Vector(_right_wall_x + 0.1, BTN_CY, BTN_CZ), Base.Vector(-1, 0, 0))
_bstem_hole = P.makeCylinder(2.1, 8.0, Base.Vector(_right_wall_x + 0.1, BTN_CY, BTN_CZ), Base.Vector(-1, 0, 0))  # Ø4.2 stem clearance
_bcham = P.makeCone(_bpocketR + 0.3, _bpocketR, 0.3, Base.Vector(_right_wall_x + 0.001, BTN_CY, BTN_CZ), Base.Vector(-1, 0, 0))  # soft mouth chamfer (catches light)
btn_cut = d1.addObject("Part::Feature", "SideButtonHole")
btn_cut.Shape = _bpocket.fuse(_bstem_hole).fuse(_bcham)

# Base body = box minus window/seat/cavity; then subtract the jack barrel hole.
cut1 = d1.addObject("Part::Cut", "CutActiveArea")
cut1.Base = box
cut1.Tool = active
cut2 = d1.addObject("Part::Cut", "CutDisplayPocket")
cut2.Base = cut1
cut2.Tool = disp_pocket
front_body = d1.addObject("Part::Cut", "FrontBodyRaw")
front_body.Base = cut2
front_body.Tool = cavity
# USB-C wall cutout (document-object chain, like the others)
cut3 = d1.addObject("Part::Cut", "CutUsbCWall")
cut3.Base = front_body
cut3.Tool = usb_cut
front_body = cut3
# jack barrel hole cut
cut4 = d1.addObject("Part::Cut", "CutJackBarrel")
cut4.Base = front_body
cut4.Tool = jack_cyl
front_body = cut4
# microSD card slot cut
cut5 = d1.addObject("Part::Cut", "CutSdSlot")
cut5.Base = front_body
cut5.Tool = sd_cut
front_body = cut5
# (scroll-wheel housing + slot + shaft are added in a POST step on the finished body)
# side-button hole (right +X wall)
cut7 = d1.addObject("Part::Cut", "CutSideButton")
cut7.Base = front_body
cut7.Tool = btn_cut
front_body = cut7
d1.recompute()
# --- Screw bosses: posts fused into the 4 corners so the back-cover M2 screws have
# material to thread into (walls alone are only 1.6mm). Boss OD 4.5, from the box
# bottom (Z=-18) up ~7mm; pilot hole r0.8 (Ø1.6) for an M2 self-tapping screw.
d1.recompute()
SCREW_XY = [(-1, -1), (1, -1), (-1, 1), (1, 1)]
bx0 = BEZ_W / 2.0 - 5.5
by0 = BEZ_L / 2.0 - 5.5
boss_objs = []
for i, (sx, sy) in enumerate(SCREW_XY):
    cx, cy = sx * bx0, sy * by0
    b = d1.addObject("Part::Cylinder", f"ScrewBoss{i}")
    b.Radius = 2.9  # OD 5.8 -> houses a Ø3.2 heat-set M2 insert with ~1.3mm wall (self-tap
                    # into SLS nylon would strip under repeated battery-service screwing)
    # Part::Cylinder placement Z is the BASE: starts at the box bottom (back-cover mating
    # face) so the back-cover screw/insert enters from the back.
    b.Height = 7.0
    b.Placement = Base.Placement(Base.Vector(cx, cy, BOX_BOT), Base.Rotation())
    boss_objs.append(b)
# PCB standoffs: posts to the PCB back plane (-4.35), in the clear zones (beside the
# battery, between the battery and the bottom connectors, and above the battery) —
# away from the connector bodies (bottom ~16mm), the top-left encoder and the bosses.
_pcb_backz = -4.35
# Standoffs on the L-board copper, clear of the battery (X-14..22, Y-10..46), the
# bottom connectors and the bosses: two on the bottom-body sides + one at the arm top.
STANDOFF_XY = [(-24, -20), (24, -20), (-22, 42), (24, 42)]
for _j, (_sx, _sy) in enumerate(STANDOFF_XY):
    _st = d1.addObject("Part::Cylinder", f"PcbStandoff{_j}")
    _st.Radius = 2.0
    _st.Height = _pcb_backz - BOX_BOT
    _st.Placement = Base.Placement(Base.Vector(_sx, _sy, BOX_BOT), Base.Rotation())
    boss_objs.append(_st)
# GUSSET RIBS: the bosses + standoffs were floating in the cavity (FrontBody was 9 disjoint
# solids). Tie each to the shell walls with ribs so the fused body is ONE solid and screws
# actually anchor to structure. Ribs run from each post out to the nearest wall(s).
_xw, _yw = BEZ_W / 2.0, BEZ_L / 2.0      # outer wall faces (+/-31.62, +/-55.31)
RIB_T = 1.4
def _rib(name, x0, y0, lx, ly, z0, h):
    _r = d1.addObject("Part::Box", name)
    _r.Length, _r.Width, _r.Height = abs(lx), abs(ly), h
    _r.Placement = Base.Placement(Base.Vector(min(x0, x0 + lx), min(y0, y0 + ly), z0), Base.Rotation())
    boss_objs.append(_r)
for _i, (sx, sy) in enumerate(SCREW_XY):
    _cx, _cy = sx * bx0, sy * by0
    _rib(f"BossRibX{_i}", _cx, _cy - RIB_T / 2.0, sx * _xw - _cx, RIB_T, BOX_BOT, 7.0)   # -> X wall
    _rib(f"BossRibY{_i}", _cx - RIB_T / 2.0, _cy, RIB_T, sy * _yw - _cy, BOX_BOT, 7.0)   # -> Y wall
for _k, (_sx, _sy) in enumerate(STANDOFF_XY):
    _sgn = 1.0 if _sx > 0 else -1.0
    _rib(f"StRibX{_k}", _sx, _sy - RIB_T / 2.0, _sgn * _xw - _sx, RIB_T, BOX_BOT, _pcb_backz - BOX_BOT)
# NOTE: battery retention is on the BACK COVER (a low frame + adhesive), NOT floating
# ribs in the front-body cavity — see PART 2. The pouch adheres to the removable cover
# and connects to the PCB via a JST connector, so it unplugs for replacement (EU
# Batteries Reg Art. 11 / repairability).
boss_fuse = d1.addObject("Part::MultiFuse", "FrontBodyWithBosses")
boss_fuse.Shapes = [front_body] + boss_objs
# pilot holes through each boss
d1.recompute()
# pilot holes: cut each pilot from the fused body via shape booleans (document-object
# chains of Part::Cut can throw NULL on thin overlaps).
d1.recompute()
_pilot_shapes = []
for i, (sx, sy) in enumerate(SCREW_XY):
    cx, cy = sx * bx0, sy * by0
    _cyl = P.makeCylinder(1.6, 5.0)  # Ø3.2 blind bore for an M2 heat-set insert (from the back)
    _cyl.Placement = Base.Placement(Base.Vector(cx, cy, BOX_BOT - 0.2), Base.Rotation())
    _pilot_shapes.append(_cyl)
for _sx, _sy in STANDOFF_XY:   # pilot holes for the PCB standoffs (M1.6 self-tap from the PCB side)
    _pilot_shapes.append(P.makeCylinder(0.8, 2.0, Base.Vector(_sx, _sy, _pcb_backz - 1.8)))
_pilot_compound = _pilot_shapes[0]
for _ps in _pilot_shapes[1:]:
    _pilot_compound = _pilot_compound.fuse(_ps)
_bossed_shape = boss_fuse.Shape.cut(_pilot_compound)
front_body = d1.addObject("Part::Feature", "FrontBodyBossed")
front_body.Shape = _bossed_shape
d1.recompute()


# Round the 4 outer vertical corners so the box reads as a polished product.
# The Cut's .Shape is derived (Base/Tool) — recompute FIRST so the boolean result
# is ready, then read its edges for the fillet.
d1.recompute()
_fb = front_body.Shape
_corner_edges = []
for _e in _fb.Edges:
    _v1 = _e.Vertexes[0].Point
    _v2 = _e.Vertexes[-1].Point
    if abs(_v2.z - _v1.z) < 9:  # box height is now ~10.4mm (was 22); catch full-height corners
        continue
    if min(abs(_v1.x), abs(_v2.x)) > 31.0 and min(abs(_v1.y), abs(_v2.y)) > 53.5:
        _corner_edges.append(_e)
_filleted_shape = None
if _corner_edges:
    try:
        _f2 = _fb.makeFillet(1.5, _corner_edges)
        if _f2.isValid():
            _filleted_shape = _f2
    except Exception:
        _filleted_shape = None
_base_front = _filleted_shape if _filleted_shape is not None else _fb
# --- Ergonomic edge treatment: chamfer the FRONT top-face outer perimeter ---
# The palm/finger contact edge around the bezel face is softened with a 0.8mm chamfer
# (the 4 vertical corners are already R1.5). The bottom edge is left square where it
# mates the back cover. Select outer edges lying on the top face (Z=BEZ_TOP).
_top_edges = []
for _e in _base_front.Edges:
    _vs = [_e.Vertexes[0].Point, _e.Vertexes[-1].Point]
    if all(abs(_v.z - BEZ_TOP) < 0.05 for _v in _vs) and \
       all((abs(_v.x) > 30.4 or abs(_v.y) > 54.0) for _v in _vs):
        _top_edges.append(_e)
_front_shape = _base_front
if _top_edges:
    try:
        _ch = _base_front.makeChamfer(0.8, _top_edges)
        if _ch.isValid():
            _front_shape = _ch
    except Exception:
        _front_shape = _base_front

# --- Scroll-wheel POCKET (Light Phone III, studied edge-on from product photos) ---
# The LP3 dial sits in a SHALLOW CIRCULAR POCKET recessed into the FLAT side face,
# roughly FLUSH, with a thin ring gap around the dial. NOT a raised collar, NOT a bump,
# NOT a cove, NOT a protruding disc. Just a shallow counterbore + shaft hole; the dial
# (assembly) sits flush in it, its knurled rim grippable via the thin ring gap.
_hz = WHEEL_CZ
_hbase_x = _left_wall_x            # -31.62 outer wall
_pocketR = WHEEL_R + 0.4          # 5.4 : small running gap around the Ø10 knurled dial
_ring_proud = 0.35                # a BARELY-there raised lip (subtle, like the LP3)
_ringR = _pocketR + 0.65          # 5.5 : THIN ring wall
# (1) fuse a low, thin raised ring around the wheel
_ring = P.makeCylinder(_ringR, _ring_proud + 1.0, Base.Vector(_hbase_x + 1.0, WHEEL_CY, _hz), Base.Vector(-1, 0, 0))
try:
    _fr3 = _front_shape.fuse(_ring)
    if _fr3.isValid():
        _front_shape = _fr3
except Exception:
    pass
_rtop = _hbase_x - _ring_proud     # -31.97 : ring top face
# (2) ROUND the ring's outer top edge so it's a soft raised lip, not a sharp chrome ring
try:
    _re = [_e for _e in _front_shape.Edges
           if hasattr(_e, "Curve") and getattr(_e.Curve, "TypeId", "") == "Part::GeomCircle"
           and abs(_e.Curve.Radius - _ringR) < 0.3 and abs(_e.CenterOfMass.x - _rtop) < 0.3
           and abs(_e.CenterOfMass.y - WHEEL_CY) < 1.0 and abs(_e.CenterOfMass.z - _hz) < 1.0]
    if _re:
        _rf = _front_shape.makeFillet(0.3, _re)
        if _rf.isValid():
            _front_shape = _rf
except Exception:
    pass
# (3) recess the wheel POCKET inside the ring; round its mouth too.
# Depth reduced so the blind floor is ~1.0mm (was ~0.5mm — too thin): strong enough to
# carry the wheel-bushing boss + a robust magnetic window (MT6701 reads through it fine).
_pocket_depth = _ring_proud + 1.1          # floor at X=-30.62 -> 0.6mm blind floor + a ~0.8mm
_pocket = P.makeCylinder(_pocketR, _pocket_depth, Base.Vector(_rtop - 0.1, WHEEL_CY, _hz), Base.Vector(1, 0, 0))  # press/spring gap behind the dial
try:
    _front_shape = _front_shape.cut(_pocket)
except Exception:
    pass
# SEAT counterbore for the EXTERNAL RETAINING BEZEL RING (it bonds / 2 micro-screws here, flush
# with the side face; its front lip captures the dial's Ø10.6 flange so the dial can't eject).
_seat = P.makeCylinder(6.7, 0.4, Base.Vector(_rtop + 0.05, WHEEL_CY, _hz), Base.Vector(1, 0, 0))
try:
    _front_shape = _front_shape.cut(_seat)
except Exception:
    pass
try:
    _me = [_e for _e in _front_shape.Edges
           if hasattr(_e, "Curve") and getattr(_e.Curve, "TypeId", "") == "Part::GeomCircle"
           and abs(_e.Curve.Radius - _pocketR) < 0.3 and abs(_e.CenterOfMass.x - _rtop) < 0.4
           and abs(_e.CenterOfMass.y - WHEEL_CY) < 1.0 and abs(_e.CenterOfMass.z - _hz) < 1.0]
    if _me:
        _mf = _front_shape.makeFillet(0.25, _me)
        if _mf.isValid():
            _front_shape = _mf
except Exception:
    pass
# NO shaft hole — the wheel uses a CONTACTLESS MAGNETIC sensor (MT6701): a diametric
# magnet on the dial hub is read THROUGH the thin blind pocket floor by a sensor PCB in
# the cavity. The floor is left as a solid ~0.5mm blind magnetic window (nothing
# penetrates the wall -> sealed, no shaft-seal needed). Production: keep the floor
# ~0.8-1.0mm thick for strength; a full magnetic field passes through the plastic fine.

front_final = d1.addObject("Part::Feature", "FrontBody")
front_final.Shape = _front_shape

# --- Internal layout datums (hidden reference envelopes: PCB + battery) ---
# BEST-PRACTICE two-region coplanar layout (per DAP teardowns — NOT a board with a
# hole in it). The plane behind the display is split into two clean solid regions:
#   * PCB  = a solid rectangle across the BOTTOM (by all the edge connectors) + a slim
#            LEFT ARM up to the left-edge encoder (an L-shaped board, common in DAPs).
#   * BATTERY = the single large rectangle filling the rest (top ~60%), the biggest
#            item, in its own bay — adhered to the back cover, USER-REPLACEABLE.
# The bottom-edge connectors set the PCB plane at device Z=-3.35 (their model z0).
PCB_T = 1.0
PCB_TOP_Z = -3.35                        # connector-set PCB plane (component/front face)
_pcb_backz = PCB_TOP_Z - PCB_T           # -4.35
# board = bottom body (holds connectors + all ICs) + a LEFT arm to the encoder and a
# (narrower) RIGHT arm to the side button -> a U/tuning-fork shape hugging the battery.
_body  = P.makeBox(56.0, 38.0, PCB_T, Base.Vector(-28.0, -52.0, _pcb_backz))         # bottom
_arm   = P.makeBox(11.0, 61.0, PCB_T, Base.Vector(-28.0, -14.0, _pcb_backz))         # left arm -> encoder (X-28..-17)
_arm_r = P.makeBox(6.0,  61.0, PCB_T, Base.Vector(22.0, -14.0, _pcb_backz))          # right arm -> button (X22..28)
_pcb = _body.fuse(_arm).fuse(_arm_r)
# clear the two BOTTOM screw bosses with CLEAN rectangular corner notches (not ugly
# circular bites): remove the outer 4mm of each bottom corner over the boss zone.
_pcb = _pcb.cut(P.makeBox(4.0, 6.0, PCB_T + 2, Base.Vector(-28.0, -52.0, _pcb_backz - 1)))   # bottom-left
_pcb = _pcb.cut(P.makeBox(4.0, 6.0, PCB_T + 2, Base.Vector(24.0, -52.0, _pcb_backz - 1)))    # bottom-right
pcb_env = d1.addObject("Part::Feature", "PcbEnvelope")
pcb_env.Shape = _pcb
# Battery: one clean rectangle filling the large top region, MAXIMISED to best
# practice. Because it sits BESIDE the PCB (not stacked on it), it uses the near-full
# interior DEPTH (cavity ceiling +2.08 .. back-cover top -6.4 = 8.48mm), not just the
# shallow slice above the PCB. Sized to clear the two arms (X-17 / X22), the top screw
# bosses (Y<47.8), the display back (Z<2.08 ceiling) and the cover, with swelling +
# adhesive clearance. This is the single biggest capacity lever.
BAT_X0, BAT_X1 = -15.0, 20.0             # 35 wide, between the (trimmed) arms
BAT_Y0, BAT_Y1 = -12.0, 47.0             # 59 tall, up to the top-boss line
BAT_BOTZ, BAT_TOPZ = -6.1, 1.0           # 7.1 deep: 0.3 adhesive gap to cover, ~1.1 to the display ceiling (swelling room)
_bat = P.makeBox(BAT_X1 - BAT_X0, BAT_Y1 - BAT_Y0, BAT_TOPZ - BAT_BOTZ,
    Base.Vector(BAT_X0, BAT_Y0, BAT_BOTZ))
bat_env = d1.addObject("Part::Feature", "BatteryEnvelope")
bat_env.Shape = _bat
BAT_W, BAT_L, BAT_CX, BAT_CY = BAT_X1 - BAT_X0, BAT_Y1 - BAT_Y0, (BAT_X0 + BAT_X1) / 2.0, (BAT_Y0 + BAT_Y1) / 2.0
_bat_cc = BAT_W * BAT_L * (BAT_TOPZ - BAT_BOTZ) / 1000.0
print("PCB L-shape (body 56x38 + arm 12x61); Battery %.0fx%.0fx%.1f = %.2f cc ~ %.0f mAh (400 Wh/L)" % (
    BAT_W, BAT_L, BAT_TOPZ - BAT_BOTZ, _bat_cc, _bat_cc * 400.0 / 3.7))

# --- Component height keep-out zones (hidden reference: the PCB layout's Z budget) ---
# FRONT side (toward display): parts grow +Z from the PCB front face (-3.35) up to a
# 0.3mm gap below the display back (+2.28) -> ~5.28mm available under the display, and
# more in the bezel-border ring. BACK side (toward cover): parts grow -Z from the PCB
# back face (-4.35) down to a 0.3mm gap above the back-cover inner face (-6.40) ->
# ~1.75mm. These are the max component heights the PCB designer must stay within.
_pcb_frontz, _pcb_backz = PCB_TOP_Z, PCB_TOP_Z - PCB_T   # -3.35, -4.35
DISP_BACKZ_REF = 2.28
COVER_INNERZ = -6.40
FRONT_CLEAR = (DISP_BACKZ_REF - 0.3) - _pcb_frontz       # under-display headroom
BACK_CLEAR = _pcb_backz - (COVER_INNERZ + 0.3)           # under-cover headroom
# component zones follow the L-shaped board footprint (bottom body only — the tall
# component space; the slim arm carries only the encoder). Front grows +Z, back -Z.
_fz = P.makeBox(56.0, 38.0, FRONT_CLEAR, Base.Vector(-28.0, -52.0, _pcb_frontz))
compz_front = d1.addObject("Part::Feature", "CompZoneFront")
compz_front.Shape = _fz
_bz = P.makeBox(56.0, 38.0, BACK_CLEAR, Base.Vector(-28.0, -52.0, _pcb_backz - BACK_CLEAR))
compz_back = d1.addObject("Part::Feature", "CompZoneBack")
compz_back.Shape = _bz
print("Component height budget: FRONT %.2fmm (under display), BACK %.2fmm (under cover)" % (FRONT_CLEAR, BACK_CLEAR))

# Recompute FIRST so all ViewObjects exist, then set colors/visibility.
d1.recompute()
set_color(front_final, (0.7, 0.7, 0.75, 0.0))
for _o in (box, active, disp_pocket, cavity, usb_cut, jack_cyl, sd_cut, btn_cut, cut1, cut2, cut3, cut4, cut5, cut7, front_body, pcb_env, bat_env, compz_front, compz_back):
    set_visible(_o, False)
set_visible(front_final, True)
d1.recompute()
save_doc(d1, os.path.join(PARTS_DIR, "soul-listener-front.FCStd"))
print("PART1 front ok:", front_final.Shape.isValid())

# ============================================================
# PART 2 — back (soul-listener-back.FCStd)
# ============================================================
d2 = App.newDocument("soul_listener_back")

back = cbox(d2, "BackCoverBlank", BEZ_W, BEZ_L, BACK_T, 0, 0, BOX_BOT - BACK_T / 2.0)

bx = BEZ_W / 2.0 - 5.5
by = BEZ_L / 2.0 - 5.5

# M2 (ISO 10642) countersunk screw holes — per best practice (web research):
#   clearance hole: ISO 273 normal fit = Ø2.4 (r 1.2), through the back cover
#   countersink:    90° included angle, head Ø4.0 seated flush at the OUTER cover
#                  face (z = BOX_BOT - BACK_T). Cone cut INTO the cover from the
#                  outer face: wide end Ø4.0 at z=-8.0, meeting the Ø2.4 hole at
#                  z=-7.2 (depth (4.0-2.4)/2 = 0.8 for 90°).
CLR_R = 1.2  # clearance hole radius (Ø2.4, ISO 273 normal for M2)
CSK_R = 2.0  # countersink radius = ISO 10642 M2 head Ø4.0
CSK_H = CSK_R - CLR_R  # 90° cone depth = 0.8
_csk_z = BOX_BOT - BACK_T  # cover outer face (cone wide end sits here)
holes = []
for i, (sx, sy) in enumerate([(-1, -1), (1, -1), (-1, 1), (1, 1)]):
    cx, cy = sx * bx, sy * by
    # through clearance hole (r 1.2) spanning the back cover + a bit
    h = d2.addObject("Part::Cylinder", f"ScrewHole{i}")
    h.Radius = CLR_R
    h.Height = BACK_T + 1.0
    h.Placement = Base.Placement(Base.Vector(cx, cy, _csk_z), Base.Rotation())
    holes.append(h)
    # 90° countersink cone cut INTO the cover: bottom face (wide Ø4.0) at the
    # outer face, top face (Ø2.4) at z = outer + 0.8 (meets the clearance hole).
    cs = d2.addObject("Part::Cone", f"Countersink{i}")
    cs.Radius1 = CSK_R  # bottom face radius (at placement z): Ø4.0 head seat
    cs.Radius2 = CLR_R  # top face radius: Ø2.4 = clearance hole mouth
    cs.Height = CSK_H
    cs.Placement = Base.Placement(Base.Vector(cx, cy, _csk_z), Base.Rotation())
    holes.append(cs)

bc = back
prev = None
for i, h in enumerate(holes):
    cutobj = d2.addObject("Part::Cut", f"BackCoverCut{i}")
    cutobj.Base = prev if prev else bc
    cutobj.Tool = h
    prev = cutobj
back_cover = prev

# --- real M2 countersunk screws (ISO 10642), oriented head-down so the head
# seats flush in the cover countersink at the outer face and the shank threads
# UP into the front-body boss (engagement >= 2x screw dia = 4mm best practice).
# The screw model is built head-up (head cone at model z ~ L..L+k); flip it 180 deg
# about X so the head points toward -Z, then translate so the head top lands at
# the cover outer face. Engagement: cover 1.6mm, screw M2x5 -> ~4.4mm in boss.
import Part as _PP
_k_head = 1.0  # model head cone height (make_m2_screw)
screws = []
for i, (sx, sy) in enumerate([(-1, -1), (1, -1), (-1, 1), (1, 1)]):
    cx, cy = sx * bx, sy * by
    s = screwm.make_m2_screw(SCREW_LEN)
    # Flip head-down so the head seats at the cover's outer face: bake a 180 deg
    # rotation about X into the geometry (rotate() can be lost on feature assign).
    _m = Base.Matrix()
    _m.rotateX(3.141592653589793)
    s = s.transformGeometry(_m)
    _z_head_top = BOX_BOT - BACK_T  # cover outer face = flush head top
    # After the flip the head top sits at local z = -(SCREW_LEN + _k_head); place so
    # the head top lands on the cover outer face and the shank end (local 0) points
    # UP into the box: tip at _z_head_top + SCREW_LEN + _k_head = -8 + 6 = -2.
    _z_place = _z_head_top + SCREW_LEN + _k_head
    f = d2.addObject("Part::Feature", f"Screw{i}")
    f.Shape = s
    f.Placement = Base.Placement(Base.Vector(cx, cy, _z_place), Base.Rotation())
    set_color(f, (0.6, 0.6, 0.65, 0.0))  # steel
    screws.append(f)

# --- Final cover: cut holes + matching corner fillet, exposed as 'BackCover' ---
# (the intermediate blank + cut chain stay hidden)
d2.recompute()
_bb = back_cover.Shape
_bcorner = []
for _e in _bb.Edges:
    _v1 = _e.Vertexes[0].Point
    _v2 = _e.Vertexes[-1].Point
    if abs(_v2.z - _v1.z) < 1.0:
        continue
    if min(abs(_v1.x), abs(_v2.x)) > 31.0 and min(abs(_v1.y), abs(_v2.y)) > 53.5:
        _bcorner.append(_e)
_back_shape = _bb  # default: the holed cut cover
if _bcorner:
    try:
        _bf = _bb.makeFillet(1.5, _bcorner)
        if _bf.isValid():
            _back_shape = _bf
    except Exception:
        _back_shape = _bb
# --- Battery retention frame on the back cover (proper exchangeability) ---
# A low wall on 3 sides of the battery footprint (X-14..19, Y-10..46) rises from the
# cover inner face (Z=BOX_BOT=-6.4) to locate the pouch; the -Y side is OPEN so the
# battery lead reaches its JST connector on the PCB. The pouch is held by a peelable
# adhesive pad to the cover, so removing the 4 back screws + peeling frees it -> a
# genuinely replaceable cell (EU Batteries Reg Art. 11). Walls are part of the cover
# (supported), unlike the earlier floating ribs.
_bfx0, _bfx1, _bfy0, _bfy1 = -15.0, 20.0, -12.0, 47.0
_wt, _wh, _wz = 1.2, 1.4, BOX_BOT     # wall thickness / height / base at cover inner face
_frame = [
    P.makeBox(_bfx1 - _bfx0 + 2 * _wt, _wt, _wh, Base.Vector(_bfx0 - _wt, _bfy1, _wz)),     # top wall
    P.makeBox(_wt, _bfy1 - _bfy0, _wh, Base.Vector(_bfx0 - _wt, _bfy0, _wz)),               # left wall
    P.makeBox(_wt, _bfy1 - _bfy0, _wh, Base.Vector(_bfx1, _bfy0, _wz)),                     # right wall
]
try:
    _back_shape = _back_shape.fuse(P.makeCompound(_frame)).removeSplitter()
except Exception:
    pass
# Ergonomic chamfer on the back cover's OUTER-face perimeter (the back hand-contact
# edge), matching the front. Outer face at Z = BOX_BOT - BACK_T = -8.0.
_outer_z = BOX_BOT - BACK_T
_be = []
for _e in _back_shape.Edges:
    _vs = [_e.Vertexes[0].Point, _e.Vertexes[-1].Point]
    if all(abs(_v.z - _outer_z) < 0.05 for _v in _vs) and \
       all((abs(_v.x) > 30.4 or abs(_v.y) > 54.0) for _v in _vs):
        _be.append(_e)
if _be:
    try:
        _bch = _back_shape.makeChamfer(0.8, _be)
        if _bch.isValid():
            _back_shape = _bch
    except Exception:
        pass
# Always expose the result as 'BackCover' (a plain Part::Feature).
back_cover_new = d2.addObject("Part::Feature", "BackCover")
back_cover_new.Shape = _back_shape
back_cover = back_cover_new
d2.recompute()
set_color(back_cover, (0.65, 0.65, 0.7, 0.0))
# hide blank + hole tooling + cut intermediates
for _o in list(d2.Objects):
    if _o.Name != "BackCover" and not _o.Name.startswith("Screw"):
        set_visible(_o, False)
d2.recompute()
save_doc(d2, os.path.join(PARTS_DIR, "soul-listener-back.FCStd"))
print("PART2 back ok, screws:", len(screws))

App.closeDocument(d1.Name)
App.closeDocument(d2.Name)
print("DONE parts")
