---
id: M32-007
title: The garden as a small world
phase: M32
status: done
depends_on: [M32-006]
branch: task/M32-007-garden-world
---

## Goal

The Garden is a small world you pan around, not a page of shelves. Folder beds sit
like clearings in a wood, placed organically around the middle; trees fill the space
between them and the wood thickens as the vault grows. Drag or the keyboard moves the
view, and a small key in a corner says what everything means.

## Context

M32-006 (the garden grows) made beds irregular and plants off-grid, but beds still
flowed in left-to-right shelves, which read as a grid. User request, 2026-12-15.

## Scope

In (`app-ui/src/shell/garden.rs`, `render.rs` key hook, `docs/DESIGN.md`):

- Beds placed on a spiral around the world's middle, first fit, each with its own gap;
  no width-driven shelves and no chunking of big beds.
- Trees (round and pine) and loose grass on the forest floor, never on a bed or its
  label; their number grows with the plant count.
- Pan: drag with the mouse, wheel or touchpad, Shift+arrows. Arrows still walk plants
  and the view follows the selection. A world smaller than the pane stays centred.
- A collapsible key in the bottom-left corner: beds, plants, leaves, blooms, fading,
  ground detail, trees, roots, and the controls.

Out: zoom, animation, saving the pan position, any change to the plant model.

## Acceptance criteria

- [x] Beds are not on shelves or a grid; no two beds or labels overlap, and no tree
      stands on a bed, at 0..1,000 notes.
- [x] Drag, wheel and Shift+arrows pan; a click without a drag still opens a note.
- [x] Arrows keep the selection in view.
- [x] The key explains every mark and can be hidden.
- [x] Xephyr walk shows a forest with clearings.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started.
- 2026-12-15 agent: beds placed first-fit on a golden-angle spiral with a per-bed gap
  (no shelves, no chunking); trees, shadows and floor grass fill the world; the pane
  pans by drag (4px click slop), wheel/touchpad and Shift+arrows, clamped to the world
  and centred when smaller; arrows pan the selection into view; the layout is cached
  per load and rem, so a pan does not redo it. First wood pass kept trees off whole bed
  bounding boxes and read as a sparse lawn; trees may now stand behind a bed (plants
  paint over them) and the count follows world area times vault growth.
- 2026-12-15 agent: Xephyr walk (79 notes, 8 beds, 1200x800 at 140%, dark and light):
  clearings in a dense wood, drag and Shift+arrows pan, arrows walk and the view
  follows, the chip and roots draw on the selection, the key folds to one Key button
  and presses on it never reach the world (logged: toggle fired, no world down/up).
  A stray note open during the walk was the harness, not the app: the window sits at
  an offset on the Xephyr screen, so absolute `xdotool` clicks landed on a plant; use
  `mousemove --window`. A 1,000-note vault was walked only by tests.
- 2026-12-15 agent: tests: beds, labels, trees and plants stay in the world and off
  each other at 0..1,000 notes and three rem sizes; beds spread both ways; the wood
  thickens with the vault; the pan clamp; the key folds and comes back.
  `./scripts/check.sh` green (800 passed).

## Result

The Garden is a small world. Folder beds sit as clearings, packed round the middle on
a spiral, in a wood of round trees and pines that thickens as the vault grows. Drag,
the wheel or Shift+arrows look around; arrows still walk plants and the view follows.
A compact key in the bottom-left corner explains beds, plants, leaves, blooms, gray,
ground detail, trees and roots, and folds away. Limits: first-fit placement and tree
packing are quadratic (a `shortcut:` note names the upgrade); adding notes can shift
later beds, as a bed's size feeds the packing; no zoom, and the pan is not saved
across restarts. Doc-only graph extraction (`/graphify --update`) was not run; the
code graph was rebuilt.
