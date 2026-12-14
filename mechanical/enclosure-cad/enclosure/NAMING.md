# soul-listener — CAD / file naming convention

Standard naming for FreeCAD documents, part files, and objects in this repo.
Regenerate parts from the builder scripts (not by hand) to keep names consistent.

## Files (in `soul-listener/enclosure/`)

| File | Content | Builder |
| --- | --- | --- |
| `soul-listener-front.FCStd` | Front bezel + box walls (ONE solid, `FrontBody`) | `build_parts.py` |
| `soul-listener-back.FCStd` | Screwable back cover + M2 screws | `build_parts.py` |
| `soul-listener-assembly.FCStd` | Full assembly (links parts + display) | `build_assembly.py` |
| `screw_model.py` | Parametric M2 countersunk socket-head screw (ISO 10642) | imported |
| `GDEY0397T81P.FCStd` | Display module (reusable part, in `../parts/`) | `build_gdey0397t81p.py` |

The enclosure is soul-listener-specific (kept in the repo). The display is a
reusable part (kept in `soulaudio/parts/`, referenced by the assembly).

## Documents (FreeCAD doc names, snake_case)

- `soul_listener_front`  — from file `soul-listener-front.FCStd`
- `soul_listener_back`   — from file `soul-listener-back.FCStd`
- `soul_listener_assembly` — from file `soul-listener-assembly.FCStd`
- Display part: `GDEY0397T81P`

Rule: document name = file base with `-` → `_` (lowercase).

## Objects (within a document, PascalCase descriptive)

- Part results: `FrontBody`, `BackCover`, `Screw0..3`
- Cut/boolean tools, named by role: `ActiveAreaCut`, `DisplayPocket`, `FPCPocket`,
  `BatteryCavity`, `CutActiveArea`, `CutDisplayPocket`, `CutFPCPocket`
- Holes / fasteners: `ScrewHole0..3`, `Countersink0..3`, `BackCoverCut0..N`
- Assembly component refs: `FrontBody`, `BackCover`, `Display`, `DisplayFPC`,
  `DisplayConn`

Rule: PascalCase, descriptive of the part's role; indexed tools get a trailing number.

## Z axis convention

- `Z = 0` is the enclosure front face top / display front plane (bezel front at Z=0).
- Positive Z is out (front/viewing side); negative Z is into the box (toward the back).
- Back cover sits at the box bottom (most negative Z).

## Verify


## Polish / appearance

- `FrontBody` outer vertical corners get a 1.5mm fillet (in `build_parts.py`) so
  the box reads as a polished product, not a sharp block.
- FreeCAD API note: fillet is `shape.makeFillet(radius, [edges])` (Shape method).
  There is no module-level `Part.makeFillet`; `Part.BRepFilletAPI` is not available
  over the MCP bridge. Fillet slows recompute — run long builds via `bg_run` + a
  `.py` file rather than inline MCP (`dotpi__freecad_execute_python` times out ~30s).

## Verify
Interference check (target `0.0` for all): `part.Shape.common(enclosure.Shape).Volume`.
Rebuild any part with its builder script if you change dimensions.
