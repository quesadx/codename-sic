---
id: M32-007
title: The garden as a small world
phase: M32
status: doing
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

- [ ] Beds are not on shelves or a grid; no two beds or labels overlap, and no tree
      stands on a bed, at 0..1,000 notes.
- [ ] Drag, wheel and Shift+arrows pan; a click without a drag still opens a note.
- [ ] Arrows keep the selection in view.
- [ ] The key explains every mark and can be hidden.
- [ ] Xephyr walk shows a forest with clearings.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started.

## Result
