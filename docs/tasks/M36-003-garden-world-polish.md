---
id: M36-003
title: Garden: free pan, more trees, a Legend, names under the beds
phase: M36
status: done
depends_on: [M36-002]
branch: task/M36-003-garden-world-polish
---

## Goal

The Garden reads comfortably: no bed is stuck half-cut against the pane edge, the
wood is a little fuller with a reason for every tree, the key is a roomy Legend in the
top-right corner, and each bed is named under its slab.

## Context

User feedback, 2026-12-15: the far-right squares were partially visible and the pan felt
tight; wanted a few more trees (each with a reason), the Key moved top right and
renamed, and bed names somewhere neater. Builds on M32-007 (world, pan) and M32-008
(meaning of every mark).

## Scope

In (`app-ui/src/shell/garden.rs`, welcome stage, `docs/DESIGN.md`):

- Pan: a world bigger than the pane drags until its edge reaches the pane's middle.
- Trees: one per three notes and never none (was one per four, none for a small folder).
- Legend: top right, renamed from Key, sections Ground / Plants / Moving, aligned rows.
- Bed labels: name and count centred under the slab's front corner.
- Zoom: pinch, Ctrl/Cmd+wheel, `+` `-` `0`; 50 to 250%, anchored at the pointer.
- Welcome garden stage: same label and a top-right Legend chip; stage 14 to 14.5rem.

Out: a saved zoom level, a zoom readout, skewed or drawn lettering (GPUI can only transform SVG, not text), zoom, new marks.

## Acceptance criteria

- [x] Edge beds can be dragged clear of the pane edge; the world can never be lost.
- [x] Every tree maps to a folder and its note count; the Legend says so.
- [x] Legend top right, folds to one `Legend` button, presses do not reach the world.
- [x] Names sit under their slab and never overlap a plant, tree or other bed.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started. Xephyr walk (104 notes, 10 folders, dark): beds at the pane
  edge cut off; names floated high above the slabs. Pan, trees, Legend and labels done;
  Xephyr re-walk: Legend open and folded, far-right drag, welcome garden step.
- 2026-12-15 agent: the welcome preview grew 6px past its stage (labels moved below), so
  the stage is 14.5rem.

- 2026-12-15 agent: user asked for zoom by gesture and keyboard. `GardenView.zoom` scales the
  rem the world is laid out and painted at (chrome stays at the window rem); Xephyr: `=`,
  `-`, `0` and Ctrl+wheel all behave. Pinch is untested (no touchpad on the host).

## Result

Drag now goes until the world's edge reaches the pane's middle. Trees are one per three
notes, at least one per folder (round in use, pine at rest). The Legend sits top right.
Bed names hang under their slab. Limit: the label width is estimated from the character
count (0.45rem each), so a wide CJK name may truncate early; the names are plain upright
text, not isometric lettering.
