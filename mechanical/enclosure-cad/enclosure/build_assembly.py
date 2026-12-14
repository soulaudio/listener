# soul-listener — final assembly (naming-standardized)
#
# NAMING CONVENTION: document = snake_case (soul_listener_assembly), parts come from
# standardized files soul-listener-front.FCStd / soul-listener-back.FCStd /
# GDEY0397T81P.FCStd. Assembly objects: PascalCase (FrontBody, BackCover, Display, ...).
#
# Best practice: each part in its OWN .fcstd file; the assembly imports their placed
# shapes and positions them. Output -> parts/soul-listener-assembly.FCStd

import os

import FreeCAD as App
import Part as P
from FreeCAD import Base

PARTS_DIR = "D:/dev/soulaudio/parts"
VENDOR_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "vendor")

def import_shape(doc, src_path, src_obj, name, z, x=0.0, y=0.0):
    """Open a part file, copy one object's placed shape into the assembly doc, position it."""
    App.openDocument(src_path)
    src = None
    for d in App.listDocuments().values():
        if d.getObject(src_obj):
            src = d
            break
    obj = src.getObject(src_obj)
    shp = obj.Shape.copy()
    shp.Placement = Base.Placement()
    shp = shp.transformGeometry(obj.Placement.toMatrix()) if obj.Placement else shp
    feat = doc.addObject("Part::Feature", name)
    feat.Shape = shp
    feat.Placement = Base.Placement(Base.Vector(x, y, z), Base.Rotation())
    return feat

# The module's ACTIVE AREA (screen) is off-center in the module frame (FPC-side
# bezel 7.72mm vs 2.5 elsewhere), so the module frame mounts offset to center the
# screen in the window. See ACT_CX/ACT_CY in build_parts.py.
MOUNT_X = -0.30
MOUNT_Y = -2.61

def set_color(obj, rgb):
    """GUI-safe: ViewObjects only exist when FreeCAD runs with a GUI."""
    try:
        if bool(App.GuiUp) and obj.ViewObject is not None:
            obj.ViewObject.ShapeColor = rgb
    except Exception:
        pass  # headless run: no GUI to color


DOC = App.newDocument("soul_listener_assembly")

# Front body: bezel + walls, placed at origin
front = import_shape(
    DOC,
    os.path.join(PARTS_DIR, "soul-listener-front.FCStd"),
    "FrontBody",
    "FrontBody",
    0.0,
)
# Back cover: screwable, at its saved position (box bottom)
back = import_shape(
    DOC,
    os.path.join(PARTS_DIR, "soul-listener-back.FCStd"),
    "BackCover",
    "BackCover",
    0.0,
)
# Screws: import each from the back part (they thread through the back cover
# into the front-body bosses). Their own part placement already sets XY/Z.
for _i in range(4):
    _s = import_shape(
        DOC,
        os.path.join(PARTS_DIR, "soul-listener-back.FCStd"),
        f"Screw{_i}",
        f"Screw{_i}",
        0.0,
    )
    set_color(_s, (0.6, 0.6, 0.65, 0.0))  # steel
# Display: screen plane at Z = BEZ_TOP-0.8 = 3.2; frame mounts at MOUNT so its
# ACTIVE AREA (screen) is centered in the front window (ACT_CX/ACT_CY offsets).
DISP_Z = (4.0 - 0.8) - 0.92  # = 2.28
disp = import_shape(
    DOC,
    os.path.join(PARTS_DIR, "GDEY0397T81P.FCStd"),
    "ModuleFrame",
    "Display",
    DISP_Z,
    MOUNT_X,
    MOUNT_Y,
)

# White e-ink active surface (the visible screen) — sits in the ModuleFrame window.
disp_face = import_shape(
    DOC,
    os.path.join(PARTS_DIR, "GDEY0397T81P.FCStd"),
    "ActiveSurface",
    "DisplayScreen",
    DISP_Z,
    MOUNT_X,
    MOUNT_Y,
)
# Folded FPC + connector follow the display (sit in the recess behind)
fpc = import_shape(
    DOC,
    os.path.join(PARTS_DIR, "GDEY0397T81P.FCStd"),
    "FPCCable",
    "DisplayFPC",
    DISP_Z,
    MOUNT_X,
    MOUNT_Y,
)
conn = import_shape(
    DOC,
    os.path.join(PARTS_DIR, "GDEY0397T81P.FCStd"),
    "FPCConnector",
    "DisplayConn",
    DISP_Z,
    MOUNT_X,
    MOUNT_Y,
)
# --- 3.5mm audio jack (CUI SJ1-3523N stereo, PCB-mount) ---
# Imported STEP (KiCad packages3D model, real-world dims). Its plug faces -Y:
# model origin maps to the -Y outer wall so the barrel (axis Y, center z=2.5)
def import_step(doc, step_path, name, x, y, z, trim_local_below=None):
    """Import a STEP shape; optionally trim below a MODEL-LOCAL z (before placement)."""
    shp = P.Shape()
    shp.read(step_path)
    if trim_local_below is not None:
        # real solder pins terminate in the (future) PCB; trim what would poke
        # below the back-cover top face so the imported part clears the cover.
        cutter = P.makeBox(60, 60, 2.0)
        cutter.Placement = Base.Placement(Base.Vector(-30, -30, trim_local_below - 2.0), Base.Rotation())
        shp = shp.cut(cutter)
    feat = doc.addObject("Part::Feature", name)
    feat.Shape = shp
    feat.Placement = Base.Placement(Base.Vector(x, y, z), Base.Rotation())
    return feat

# jack origin z = -3.35 (PCB plane). Body top (model 5.5) -> 2.15 < module back
# 2.28. Barrel center (model z 2.5) -> -0.85 matches the wall hole JACK_Z.
# Model z=0 sits at device -3.35; back-cover top is device -6.4, so trim pins
# below model z -2.95 (= device -6.3, 0.1 clear of the cover).
jack = import_step(
    DOC,
    os.path.join(VENDOR_DIR, "jack-sj1-3523n.step"),
    "AudioJack",
    17.67,         # X: equal ~7mm gap from USB-C (equal-gap layout)
    -48.51,        # plug face (model y=-6.8) at -Y wall (-55.31)
    -3.35,         # model z=0 = PCB plane; barrel lands on PORT_CZ=-0.85 (the row)
    trim_local_below=-2.95,
)
set_color(jack, (0.05, 0.05, 0.06, 0.0))  # black PBT housing

# --- USB-C charging port (GCT USB4085, 16-pin USB 2.0 Type-C) ---
# CENTERED on the -Y bottom edge (X=0). Model socket faces -Y; x-center is +3.0
# so origin X=-3.0 centers it. Socket face (model y=-8.55) sits at the wall outer
# face (-55.31): origin Y=-46.76. Model z=0 = same PCB plane as the jack (-3.35).
# Lowest model point (pins, z=-2.11) -> device -5.46, above the cover (-6.4):
# no trim needed.
usbc = import_step(
    DOC,
    os.path.join(VENDOR_DIR, "usb4085.step"),
    "UsbCPort",
    -0.55,         # X: model centre +3 -> device X=+2.45 (equal-gap layout)
    -46.76,
    -2.72,         # z: shell centre lands on PORT_CZ=-0.85 (aligned row)
)
set_color(usbc, (0.60, 0.62, 0.66, 0.0))  # nickel shell / light grey

# --- microSD card reader (Hirose DM3AT-SF-PEJM5, push-push), LEFT of USB-C ---
# Card mouth faces -Y. The socket (13.85w x 16.15d x 1.68t) sits just BEHIND the
# inner wall face (-53.71) so only the card passes through the case slot; its body
# stays inside the cavity. Model mouth (YMin=-8.325) -> device -53.63: y=-45.30.
# Bottom (model z0) on the PCB plane (-3.35). X=-16 clears USB-C and the boss.
sd = import_step(
    DOC,
    os.path.join(VENDOR_DIR, "microsd-dm3at-sf-pejm5.step"),
    "SdReader",
    -15.22,        # X: equal ~7mm gap from USB-C (equal-gap layout)
    -45.30,
    -1.80,         # z: card channel lands on PORT_CZ=-0.85 (aligned row)
)
set_color(sd, (0.60, 0.62, 0.66, 0.0))  # nickel/steel shell

# --- Scroll WHEEL (Light Phone III style): knurled wheel POINTING OUT the LEFT ---
# The wheel's axis points OUTWARD to the left (-X). Twist it (about X) to scroll,
# press it in to click. External wheel on a shaft to a rotary encoder + pushbutton
# (Bourns PEC11R / ALPS EC11) inside. Matches WHEEL_CY/CZ in build_parts.py.
import math as _math
_wcy, _wcz = -8.0, -2.0     # mid-edge (~47mm from bottom) = comfortable thumb-reach band
_wall = -31.62
_ax = Base.Vector(1, 0, 0)  # dial axis (points inward +X; the dial builds outward toward -X)
# DIAL geometry driven by the ergonomics research (docs/research/...scroll-wheel...):
#  - Ø10 (R5.0) to clear the 9.2/9.6mm thumb-target minimum
#  - a real thumbwheel PROUD ~1.6mm so a fingertip can catch + twist it
#  - STRAIGHT / AXIAL knurl on the cylindrical RIM (ridges parallel to the axis = the
#    twisting grip; knurl gives slip-resistance/registration, not torque, at this size)
#  - a smooth beveled nose to a smooth center cap (soft, LP3-like face)
_R = 5.0            # rim radius (Ø10)
_Rcap = 3.1         # smooth center-cap / bevel-top radius
_proud = 1.6        # rim protrusion beyond the flat side
_x_face = _wall - _proud   # -33.22 : outer (smooth cap) face
_x_bevel = _x_face + 0.7   # -32.52 : where the nose bevel meets the cylindrical rim
_x_in = -31.42             # inner end; leaves a ~0.4mm press-travel gap to the (thicker) blind floor
# nose bevel: frustum small (Rcap) at the face -> full R at the bevel plane (the soft nose)
_cap = P.makeCone(_Rcap, _R, _x_bevel - _x_face, Base.Vector(_x_face, _wcy, _wcz), _ax)
# cylindrical rim body (the knurled grip + the part seated in the pocket)
_body = P.makeCylinder(_R, _x_in - _x_bevel, Base.Vector(_x_bevel, _wcy, _wcz), _ax)
_wheel = _cap.fuse(_body)
# soften the smooth cap's top edge
_cc = P.makeCone(_Rcap, _Rcap - 0.3, 0.3, Base.Vector(_x_face, _wcy, _wcz), _ax)
try:
    _wheel = _wheel.cut(_cc)
except Exception:
    pass
# STRAIGHT/AXIAL KNURL: ~40 fine grooves along the rim (medium pitch ~0.8mm on Ø10)
_N, _fr = 40, 0.19
_flutes = [P.makeCylinder(_fr, _proud + 0.6,
    Base.Vector(_x_face - 0.1, _wcy + _R * _math.cos(2 * _math.pi * _i / _N),
                _wcz + _R * _math.sin(2 * _math.pi * _i / _N)), _ax)
    for _i in range(_N)]
try:
    _wheel = _wheel.cut(P.makeCompound(_flutes))
except Exception:
    pass
# central mounting hub embedded in the dial back (carries the on-axis magnet; the dial's
# radial journal is its RIM in the pocket wall). Spans X[_x_in-0.7 .. _x_in] within the dial.
_hub = P.makeCylinder(2.2, 0.7, Base.Vector(_x_in - 0.7, _wcy, _wcz), _ax)
try:
    _wheel = _wheel.fuse(_hub)
except Exception:
    pass
# base FLANGE (Ø10.6, just wider than the Ø10 knurled rim): it seats in the pocket as the
# radial JOURNAL and is CAPTURED by the external bezel ring for retention (decided: external
# retaining bezel ring — the only scheme that fits the shallow 12mm-thick packaging).
_flange = P.makeCylinder(5.3, _x_in + 32.0, Base.Vector(-32.0, _wcy, _wcz), _ax)  # -32.0..-31.42
try:
    _wheel = _wheel.fuse(_flange)
except Exception:
    pass
wheel = DOC.addObject("Part::Feature", "ScrollWheel")
wheel.Shape = _wheel
set_color(wheel, (0.16, 0.16, 0.18, 0.0))  # dark knurled dial (LP3-like)
# --- CONTACTLESS MAGNETIC pickup (MT6701) — NOTHING penetrates the wall ---
# An ON-AXIS diametric magnet on the dial back is read THROUGH the ~1.0mm blind floor by the
# MT6701 in the cavity (~1.8mm gap). ROTATION = angle. PRESS-TO-CLICK: the dial translates
# ~0.3mm inward and the MT6701 senses the SHRINKING air-gap via its built-in AXIAL-PUSH — so
# there is NO switch inside the sealed cavity (a dome there would be mechanically unreachable
# through the sealed wall — corrected). Tactile 'click' = the return spring + an optional
# detent plate. (Ø4 magnet shown; the MT6701 DS prefers Ø6×2.5 diametric at ~1–2mm if space allows.)
_magnet = P.makeCylinder(2.5, 1.2, Base.Vector(_x_in - 1.2, _wcy, _wcz), _ax)  # Ø5, on-axis, face at the dial back
mag = DOC.addObject("Part::Feature", "WheelMagnet")
mag.Shape = _magnet
set_color(mag, (0.78, 0.78, 0.80, 0.0))  # nickel-plated diametric magnet
# MT6701 sensor daughterboard in the ~2mm cavity gap between the wall (X-30.02) and the PCB
# left arm (X-28) — on-axis, facing the magnet through the ~0.6mm blind floor. Clear of both.
_sensor = P.makeBox(1.0, 7.0, 7.0, Base.Vector(-29.6, _wcy - 3.5, _wcz - 4.0))
_mt = P.makeBox(1.2, 3.0, 3.0, Base.Vector(-29.8, _wcy - 1.5, _wcz - 1.5))  # the MT6701 IC
sens = DOC.addObject("Part::Feature", "WheelSensorPCB")
sens.Shape = _sensor.fuse(_mt)
set_color(sens, (0.08, 0.42, 0.20, 0.0))  # green PCB
# --- wheel SUPPORT + RETENTION ---
# RADIAL JOURNAL: an inserted low-friction sleeve lining the pocket wall; the dial rim rotates
# in its bore (a printed nylon bore can't hold a running fit -> POM/metal sleeve).
_bush = P.makeCylinder(5.38, 1.2, Base.Vector(-32.0, _wcy, _wcz), _ax)
_bush = _bush.cut(P.makeCylinder(5.05, 1.4, Base.Vector(-32.1, _wcy, _wcz), _ax))
bear = DOC.addObject("Part::Feature", "WheelBushing")
bear.Shape = _bush
set_color(bear, (0.85, 0.85, 0.86, 0.0))  # PTFE/POM low-friction sleeve
# EXTERNAL RETAINING BEZEL RING (fixed to the frame, bonded/2 micro-screws): a stepped bore —
# a front LIP (Ø10.1, the Ø10 rim passes) over a CHAMBER (Ø11.2, holds the Ø10.6 flange). The
# lip captures the flange from the front so the dial can't eject, yet rotates + presses ~0.3mm.
_bez = P.makeCylinder(6.6, 0.88, Base.Vector(-32.5, _wcy, _wcz), _ax)               # OD Ø13.2, -32.5..-31.62
_bez = _bez.cut(P.makeCylinder(5.05, 1.0, Base.Vector(-32.6, _wcy, _wcz), _ax))     # front lip bore Ø10.1
_bez = _bez.cut(P.makeCylinder(5.6, 0.55, Base.Vector(-32.05, _wcy, _wcz), _ax))    # flange chamber Ø11.2
bez = DOC.addObject("Part::Feature", "WheelBezelRing")
bez.Shape = _bez
set_color(bez, (0.55, 0.55, 0.58, 0.0))  # retaining bezel ring (matches trim)
# NON-FERROUS wave-washer RETURN spring in the deeper press gap, OFF the magnet axis (a steel
# spring in the magnet->sensor path would corrupt the MT6701 angle + push readings).
_spring = P.makeTorus(3.05, 0.15, Base.Vector(_x_in + 0.45, _wcy, _wcz), _ax)
wspr = DOC.addObject("Part::Feature", "WheelReturnSpring")
wspr.Shape = _spring
set_color(wspr, (0.72, 0.58, 0.40, 0.0))  # phosphor-bronze (non-magnetic)

# --- Side BUTTON on the RIGHT (+X) edge, symmetrical to the wheel ---
# MODERN FLUSH, colour-matched cap: seats in the wall pocket with a tight ~0.2mm seam,
# sits ~0.25mm proud (near-flush) with a chamfered top edge, SAME finish as the frame
# (delineated only by the seam). A rigid plunger drives a tactile side switch on the PCB.
_bcy, _bcz = -8.0, -1.2     # symmetric to the wheel at the mid-edge reach band
_rwall = 31.62
_cap_proud = 0.25           # near-flush
_capR = 3.4                 # Ø6.8 cap -> ~0.2mm seam in the Ø7.2 pocket
_cap_thk = 1.10             # leaves a ~0.4mm gap to the pocket floor for the plunger seal
_cap_top = _rwall + _cap_proud                      # +31.87
_bcap = P.makeCylinder(_capR, _cap_thk, Base.Vector(_cap_top - _cap_thk, _bcy, _bcz), Base.Vector(1, 0, 0))
# chamfer the cap's outer top edge so the near-flush face catches light (defines it)
_bcc = P.makeCone(_capR, _capR - 0.3, 0.3, Base.Vector(_cap_top, _bcy, _bcz), Base.Vector(-1, 0, 0))
try:
    _bcap = _bcap.cut(_bcc)
except Exception:
    pass
# rigid plunger stem to JUST short of the tactile switch actuator face (X~27.5), so the cap
# seats flush and total in-travel <= the dome stroke (was 5.0mm -> plunger crushed the switch)
_bcap = _bcap.fuse(P.makeCylinder(1.75, 3.15, Base.Vector(_cap_top - _cap_thk, _bcy, _bcz), Base.Vector(-1, 0, 0)))
sidebtn = DOC.addObject("Part::Feature", "SideButton")
sidebtn.Shape = _bcap
set_color(sidebtn, (0.62, 0.62, 0.66, 0.0))  # SAME finish as the enclosure (monolithic look)
# tactile side switch (SMD dome) on the PCB right arm, behind the plunger at button height
_bsw = P.makeBox(3.0, 4.0, 3.0, Base.Vector(24.5, _bcy - 2.0, _bcz - 1.5))
switch = DOC.addObject("Part::Feature", "SideSwitch")
switch.Shape = _bsw
set_color(switch, (0.12, 0.12, 0.13, 0.0))  # black switch
# --- BUTTON BOOT: flexible silicone gaiter over the plunger (best practice vs a piston O-ring) ---
# Seals the flush-button opening while the plunger presses through — zero sliding wear, crisper
# feel, better ingress than an O-ring. A sealing flange at the pocket floor + a gaiter wall up to
# the cap back, wrapping the plunger.
_boot_floor = _rwall - 1.25                # pocket floor +30.37
_boot_back = _cap_top - _cap_thk           # cap back +30.77
_bflange = P.makeCylinder(3.4, 0.35, Base.Vector(_boot_floor, _bcy, _bcz), Base.Vector(1, 0, 0))
_bflange = _bflange.cut(P.makeCylinder(1.9, 0.5, Base.Vector(_boot_floor - 0.1, _bcy, _bcz), Base.Vector(1, 0, 0)))
_gaiter = P.makeCylinder(2.4, _boot_back - _boot_floor, Base.Vector(_boot_floor, _bcy, _bcz), Base.Vector(1, 0, 0))
_gaiter = _gaiter.cut(P.makeCylinder(1.9, (_boot_back - _boot_floor) + 0.1, Base.Vector(_boot_floor - 0.05, _bcy, _bcz), Base.Vector(1, 0, 0)))
_boot = _bflange.fuse(_gaiter)
btnboot = DOC.addObject("Part::Feature", "ButtonBoot")
btnboot.Shape = _boot
set_color(btnboot, (0.14, 0.14, 0.16, 0.0))  # silicone boot

# --- Main PCB + battery (imported from the front part's reference envelopes) ---
# The PCB (green board with the battery cut-out + corner reliefs) and the ~1466 mAh
# battery are modeled as datums in build_parts.py; import their shapes here so the
# assembly is the COMPLETE, populated device.
pcb = import_shape(DOC, os.path.join(PARTS_DIR, "soul-listener-front.FCStd"),
                   "PcbEnvelope", "MainPCB", 0.0)
set_color(pcb, (0.08, 0.42, 0.20, 0.0))   # PCB green
battery = import_shape(DOC, os.path.join(PARTS_DIR, "soul-listener-front.FCStd"),
                       "BatteryEnvelope", "Battery", 0.0)
set_color(battery, (0.14, 0.16, 0.22, 0.0))  # dark Li-Po pouch

# --- Representative components on the PCB front face (illustrative until real layout) ---
# Front (component) face at Z=-3.35; parts grow +Z. Placed on the PCB copper regions
# (bottom strip below the battery + side strips), zoned: ANALOG (DAC + clocks) near the
# 3.5mm jack for a short signal path, POWER (buck inductor) away from it, MCU central.
_PCBF = -3.35
def _comp(name, w, l, h, cx, cy, rgb):
    b = P.makeBox(w, l, h, Base.Vector(cx - w / 2.0, cy - l / 2.0, _PCBF))
    o = DOC.addObject("Part::Feature", name); o.Shape = b
    set_color(o, rgb + (0.0,))
    return o
# All on the bottom-body IC band (Y -36..-16), above the connectors; analog (DAC +
# clocks) near the jack (X+17.67), power/charger apart. (BT module is DNP/external —
# it doesn't fit the wired board cleanly, so it's not shown; see spec §12.)
_comp("U1_MCU",    11.0, 11.0, 1.4, -7.0, -28.0, (0.10, 0.10, 0.12))   # STM32H7A3, central
_comp("U2_DAC",     5.0,  5.0, 1.0, 12.0, -24.0, (0.10, 0.10, 0.12))   # CS43131, analog near jack
_comp("Y1_OSC",     2.5,  2.0, 1.0, 17.0, -23.0, (0.55, 0.55, 0.58))   # 22.5792 MHz
_comp("Y2_OSC",     2.5,  2.0, 1.0, 17.0, -25.5, (0.55, 0.55, 0.58))   # 24.576 MHz
_comp("L1_BUCK",    4.0,  4.0, 2.0, -18.0, -24.0, (0.20, 0.20, 0.22))  # buck inductor, power (left)
_comp("U3_CHG",     3.0,  3.0, 1.0, 20.0, -31.0, (0.10, 0.10, 0.12))   # BQ21080 charger
_comp("U4_GAUGE",   2.0,  2.0, 0.8, 23.0, -27.0, (0.10, 0.10, 0.12))   # MAX17048 gauge
# Top-edge connector row (facing the battery): display FPC (left) + battery JST (right).
# JST-PH: the cell UNPLUGS for replacement (not soldered). White housing + short lead.
_jst = P.makeBox(5.0, 4.5, 2.5, Base.Vector(5.5, -18.75, _PCBF))
_jsto = DOC.addObject("Part::Feature", "BatteryConn"); _jsto.Shape = _jst
set_color(_jsto, (0.90, 0.90, 0.88, 0.0))   # white JST housing
_lead = P.makeBox(3.0, 6.0, 1.2, Base.Vector(6.5, -14.0, -2.0))   # short lead up to the battery
_leado = DOC.addObject("Part::Feature", "BatteryLead"); _leado.Shape = _lead
set_color(_leado, (0.65, 0.20, 0.20, 0.0))  # red/black lead

# --- Display retention: perimeter foam/adhesive gasket ---
# The e-ink module is captured by the bezel lip at the front; a thin perimeter
# foam+adhesive gasket bonds/cushions it against the bezel seat so it can't rattle
# or fall back. Modeled as a ~2.5mm-wide ring around the module footprint at its
# back plane (Z 2.28), filling to the cavity ceiling (2.08).
import math as _m2
_gouter = P.makeBox(56.24, 96.62, 0.30, Base.Vector(-28.12 - 0.30, -48.31 - 2.61, 1.98))   # top at 2.28 = display back
_ginner = P.makeBox(56.24 - 5.0, 96.62 - 5.0, 1.0, Base.Vector(-28.12 - 0.30 + 2.5, -48.31 - 2.61 + 2.5, 1.68))
_gasket = _gouter.cut(_ginner)
_gk = DOC.addObject("Part::Feature", "DisplayGasket"); _gk.Shape = _gasket
set_color(_gk, (0.30, 0.30, 0.32, 0.0))  # dark foam gasket

# --- Display FPC mating connector (24-pin 0.5mm ZIF) on the main PCB + flex drop ---
# The module's flex exits its -Y edge, folds DOWN ~5.6mm and lands flat in a ZIF
# connector on the PCB front face (X0, Y-16). The connector is on the PCB body top
# edge, clear of the battery above and the ICs below.
_fpccon = P.makeBox(13.0, 5.0, 1.5, Base.Vector(-13.5, -19.0, _PCBF))   # left of centre, X-13.5..-0.5
_fc = DOC.addObject("Part::Feature", "FpcConnector"); _fc.Shape = _fpccon
set_color(_fc, (0.10, 0.10, 0.11, 0.0))  # black ZIF
# flex drop: a thin ribbon from the module -Y edge (Z~2.1) down to the ZIF (Z-3.35)
_flexdrop = P.makeBox(11.0, 0.3, 5.6, Base.Vector(-12.5, -16.5, _PCBF))
_fd = DOC.addObject("Part::Feature", "FpcDrop"); _fd.Shape = _flexdrop
set_color(_fd, (0.85, 0.45, 0.10, 0.0))  # amber flex

# Preserve per-part colors (match the source part files)
set_color(front, (0.7, 0.7, 0.75, 0.0))
set_color(back, (0.65, 0.65, 0.7, 0.0))
set_color(disp, (0.88, 0.88, 0.88, 0.0))
set_color(disp_face, (0.95, 0.95, 0.93, 0.0))  # white e-ink screen
set_color(fpc, (0.85, 0.45, 0.10, 0.0))
set_color(conn, (0.10, 0.10, 0.11, 0.0))

DOC.recompute()
_final = os.path.join(PARTS_DIR, "soul-listener-assembly.FCStd")
try:
    DOC.saveAs(_final)
except Exception as _e:
    # FreeCAD's zip writer intermittently trips a Windows sharing/AV lock on the
    # large multi-BREP write; write to system temp then copy the bytes into place.
    import shutil
    import tempfile
    _tmp = os.path.join(tempfile.gettempdir(), "soul-listener-assembly.FCStd")
    DOC.saveAs(_tmp)
    shutil.copyfile(_tmp, _final)
    print("saved via temp fallback:", _e)
print("ASSEMBLY OK:", [o.Name for o in DOC.Objects])
