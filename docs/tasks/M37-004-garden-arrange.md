---
id: M37-004
title: Arrange the Garden's beds on a grid
phase: M37
status: done
depends_on: []
branch: task/M37-004-garden-arrange
---

## Goal

In the Garden the user can pick up a whole bed (a folder's gray slab, its plants and
its name) and put it down on another cell of a tile grid, Clash of Clans style. Beds
never overlap, the arrangement is saved in the vault and survives a reload.

## Scope

In:

- Arrange mode: the legend's Arrange / Done button or `M`. It shows the iso grid; a
  press on a bed picks it up, it snaps cell by cell, a refused cell is tinted red and the
  bed stays on its last free cell. `Escape` steps back: bed in hand, then arranging, then
  the tab.
- Placement on integer cells in tile units (`Plot.cell`), replacing the golden-angle
  spiral. A bed's room (slab, headroom, name and a margin for the wood) may not touch
  another's; saved beds are placed first, a clash or a new folder takes the nearest free
  cell, nearest by screen distance.
- `<vault>/.ksic/garden.json` (`app_runtime::garden`): `{"beds": {"folder": [u, v]}}`,
  atomic, loaded with the garden off the UI thread and saved after a drop. Not in
  `.ksic/.gitignore`, so it commits with the vault; `workspace.json` is disposable and
  was the wrong home. A missing or bad file means an unarranged garden.
- Painter draws beds back to front by depth, since bed order no longer is depth order.

Out:

- Auto-scroll at the pane edge while carrying (wheel and trackpad still pan).
- Moving a bed with the keyboard, and rotating or resizing beds.

## Acceptance criteria

- [x] Beds snap to cells, never overlap, and a taken cell is refused and marked.
- [x] The layout is written to `.ksic/garden.json` and read back; a cancelled move writes
      nothing.
- [x] A bed that grows or a new folder never bumps a bed the user placed.
- [x] Existing layout invariants hold (labels, trees, world bounds); the welcome preview
      still fits its stage.
- [x] Every slab corner and plant cell lies on a grid line, 1x1 beds included.
- [x] The legend is folded by default and opens from an icon.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib garden
nix develop -c cargo test -p app-runtime garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started; branch from the hover-marker fix (M37-003).
- 2026-12-15 agent: first cut tested footprints on the cell grid only; the label,
  stem and tree tests failed, so validity uses the screen rooms as before and cells only
  quantise where a bed may stand. Tiles are 48 px half-width at 16 px rem, so a step is
  coarse; the welcome demo pins its two beds on cells that fit its stage.

- 2026-12-15 agent: polish after review. The seeded corner pushes made every slab (1x1
  beds worst) sit a few pixels off the grid lines, so slabs are now exact rhombi on grid
  lines (`every_bed_stands_exactly_on_the_grid`). The legend starts folded behind an
  `Info` icon button (tooltip, lit while open) instead of a text button.
- 2026-12-15 agent: a carried bed was refused almost everywhere because validity used
  each bed's whole screen room (name, headroom, grove). A placed bed is now judged on
  cells only, with a one-tile gap (`claim`/`clear`), so beds pack tight by hand; the
  roomier rule still guides auto-placement of new folders. The arrange and legend
  controls are one bar, `Arrange | (i)`, cut by the shared full-height divider.
- Seen once: `app-core` `concurrent_first_opens_do_not_report_a_locked_database` flaked
  on a run and on unmodified code; it passed on re-run. Not touched.

## Result

Arrange mode, grid placement and `.ksic/garden.json` shipped. Shell tests carry a bed onto
a neighbour (refused), clear of it (moved, saved, on disk equals on screen) and cancel
with Escape.

UI evidence (Xephyr, 1200x800 window): `M` and the Done button toggle arrange mode, the iso
grid draws under the beds, the status bar reads `Arranging · 4 beds`. Picking a bed up
and dropping it could not be driven there: this Xephyr has no XInput pointers, so the
button release never reaches the app and `xdotool` drags only panned. A lost release is
handled in the app (a move with no button held drops the bed where it last fitted), and the
drop, the refusal, the save and Escape are covered by the shell tests above.

Not run: `/graphify . --update` (AGENTS.md asks for it after doc edits).

Follow-ups: auto-scroll at the pane edge while carrying; a keyboard way to move a bed.
