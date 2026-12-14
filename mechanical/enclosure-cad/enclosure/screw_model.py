# M2 countersunk socket-head screw (ISO 10642 / DIN 7991) — geometric model.
# Proper small screw for the premium-look back cover. Thread is cosmetic
# (simple helical ridge), head is conical countersunk with a hex socket.
#
# ISO 10642 M2 countersunk socket head dimensions (approx, per standard):
#   nominal dia d        = 2.0 mm
#   head dia dk          = 4.0 mm
#   head height k        = 1.0 mm
#   countersunk cone angle = 90 deg
#   socket size (hex)    = 1.5 mm (AF)
#   socket depth         = 0.5 mm
#   thread pitch P       = 0.4 mm
#   thread minor dia     = 1.6 mm
#
# Length is parametric (screw length below the head).

import math

import FreeCAD as App
import Part as P
from FreeCAD import Base


def make_m2_screw(length_mm=6.0):
    """Return a Part Shape: a proper M2 countersunk socket-head screw."""
    d = 2.0  # nominal dia
    dk = 4.0  # head dia
    k = 1.0  # head height (conical)
    af = 1.5  # hex socket AF
    sock_dep = 0.5
    p = 0.4  # thread pitch
    minor = 1.6  # thread minor dia
    L = length_mm  # threaded length below head

    shapes = []

    # --- Countersunk conical head ---
    # A cone from dk (at top) tapering to d (at bottom), height k.
    head = P.makeCone(d / 2.0, dk / 2.0, k)  # radius top(bottom), radius bottom(top)
    # makeCone(r1, r2, h): r1=bottom radius, r2=top radius. We want top=dk/2, bottom=d/2.
    # So r1=d/2 (bottom, against shank), r2=dk/2 (top).
    head = P.makeCone(d / 2.0, dk / 2.0, k)
    head.Placement = Base.Placement(
        Base.Vector(0, 0, L), Base.Rotation()
    )  # head sits above the threaded length
    shapes.append(head)

    # --- Hex socket in the head top ---
    sock = P.makePolygon(
        [
            Base.Vector(af / 2.0, 0, 0),
            Base.Vector(af / 4.0, af * math.sqrt(3) / 4.0, 0),
            Base.Vector(-af / 4.0, af * math.sqrt(3) / 4.0, 0),
            Base.Vector(-af / 2.0, 0, 0),
            Base.Vector(-af / 4.0, -af * math.sqrt(3) / 4.0, 0),
            Base.Vector(af / 4.0, -af * math.sqrt(3) / 4.0, 0),
            Base.Vector(af / 2.0, 0, 0),
        ]
    )
    sock_wire = P.Wire(sock)
    sock_face = P.Face(sock_wire)
    sock_solid = sock_face.extrude(Base.Vector(0, 0, sock_dep + 0.1))
    sock_solid.Placement = Base.Placement(
        Base.Vector(0, 0, L + k - sock_dep), Base.Rotation()
    )
    shapes.append(sock_solid)

    # --- Threaded shank (cosmetic) ---
    shank = P.makeCylinder(d / 2.0, L)
    shank.Placement = Base.Placement(Base.Vector(0, 0, 0), Base.Rotation())
    shapes.append(shank)

    # --- Thread ridge (cosmetic helical cuts) ---
    n_turns = int(L / p)
    for i in range(n_turns):
        z0 = i * p
        # a shallow conical ring groove
        groove = P.makeCone(minor / 2.0, d / 2.0, p * 0.5)
        groove.Placement = Base.Placement(Base.Vector(0, 0, z0), Base.Rotation())
        shapes.append(groove)

    # Build: head + shank, subtract socket + grooves
    base = shapes[0].fuse(shank)
    # subtract socket
    cut = base.cut(sock_solid)
    # subtract grooves (thread)
    for g in shapes[3:]:
        cut = cut.cut(g)
    return cut


if __name__ == "__main__":
    d = App.newDocument("ScrewBuild")
    s = make_m2_screw(6.0)
    fe = d.addObject("Part::Feature", "Screw")
    fe.Shape = s
