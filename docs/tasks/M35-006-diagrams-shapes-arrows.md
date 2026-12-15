---
id: M35-006
title: Diagrams: diamond, rounded boxes, bound arrows
phase: M35
status: done
depends_on: [M35-004]
branch: "task/M35-006-diagrams-shapes-arrows"
---

## Goal

Flowcharts and graphs: a diamond and a rounded box, text inside shapes, and arrows that are bound to shapes at
both ends and follow them when they move. Straight arrows clipped to the shape outline; no routing.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- Shapes `diamond` and rounded `rect`; labels inside closed shapes.
- Arrow endpoints bind to the shape under them (`from`, `to`) and follow moves, resizes and undo.
- Deleting a shape unbinds its arrows.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [x] A flowchart can be built with the keyboard and the pointer.
- [x] Bound arrows are correct in the saved SVG (absolute coordinates), not only on screen.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: the diamond and its tool/key already existed from M35-001. Added to the format
  (all optional, so older files read unchanged): `round` on rectangles, `from`/`to` on arrows, and
  `text` on any box as a centred label. `Element::boundary_toward` clips a line at a rectangle, ellipse or
  diamond outline; `reflow` keeps every bound arrow on its shapes after any move, resize, nudge, delete,
  duplicate or end-drag. Rules: an arrow dropped on the smallest box under it binds; moving an arrow
  without its shape unbinds it; deleting a shape frees the arrow where it was; copying an arrow with its
  shapes rewires the copy, copying it alone leaves it free. Enter, or a double-click, edits a box's label
  (clearing it keeps the shape). Labelled boxes are picked from inside. The SVG carries absolute arrow
  coordinates, labels as centred `<text>` and `rx`/`ry` for round corners, so no viewer needs the bindings.
- Tests: 10 new in `app-draw` (binding, follow through move/resize/undo, delete, detach, rebind, duplicate,
  labels, round, outline maths, file) and 1 in the shell (flowchart through the file). Xephyr run: a labelled
  box and a diamond joined by an arrow; moving the box with shift+arrow moved the arrow's end along its edge.
- Not done by design: orthogonal routing and arrows that attach to a chosen side (straight lines only),
  wrapping of long labels (one line per `\n`).

## Result

Flowcharts and graphs can be built with the pointer or the keyboard, and the arrows stay attached.
Next: M35-007.
