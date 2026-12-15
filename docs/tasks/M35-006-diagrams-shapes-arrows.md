---
id: M35-006
title: Diagrams: diamond, rounded boxes, bound arrows
phase: M35
status: doing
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

- [ ] A flowchart can be built with the keyboard and the pointer.
- [ ] Bound arrows are correct in the saved SVG (absolute coordinates), not only on screen.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
