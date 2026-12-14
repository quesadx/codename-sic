---
id: M28-001
title: Garden layout and interaction polish
phase: M28
status: done
depends_on: []
branch: "task/M28-001-garden-polish"
---

## Goal

Make the Garden a finished surface: plots that use the pane instead of one full row
per folder, nameplates that name a note whole instead of truncating every title,
plants that read as plants at a glance, and the interaction edges a user hits while
walking the garden.

## Context

M25-001 gave the Garden iso plots. A Xephyr walk of the result found: one plot per
row even when three small beds would fit side by side (a 40-note vault scrolled four
screens); every nameplate was one 64px tile, so `Lecture 01`…`05` all read `Lecture…`
and the name was the only way to tell two notes apart; leaves were tiny slivers
against 64px stems; a reload (save, rename, new note) renumbered plants and the
keyboard selection jumped to whatever landed on the old index; the wheel left a hover
naming a plant that had scrolled away; and ctrl-click, which opens a new tab in the
tree, did nothing here.

## Scope

In (all in `app-ui/src/shell/garden.rs` unless named):

- `Layout::compute`: two passes. Chunks (`Chunk`) are built per bed first (wrap when
  a bed outgrows the width, keeping chunks two rows deep), then packed into shelves
  left to right, wrapping below; plots on a shelf share their label line and top line.
- `Spot.plate` and `Layout::hit`: nameplates are hit first and can span two tiles;
  tile and stem hits stay in front-most order.
- Nameplates: two tiles wide, centred, masked against roots; the selection's name is
  drawn last, whole, up to the pane width.
- `GardenView::set`: replaces `clamp`; keeps the keyboard selection by note path
  across reloads and drops the hover.
- Interaction: ctrl-click opens a new tab (`tree::note_listed` guard, same as the
  tree); the wheel drops the hover; the pane shows the pointer cursor over a plant.
- Leaves: longer and wider (`spacing * 1.6`), so a referenced note reads as a leafy
  plant beside a bare one.
- `docs/DESIGN.md` Garden bullet; trailing scroll gap trimmed.

Out: zoom/pan/rotate, drag planting, garden search/filter, a right-click plant menu,
persistence of garden layout, and any change to the plant model or encodings.

## Acceptance

- [x] Small beds share one shelf and their labels never overlap; a bed wider than the
      pane wraps below (layout test over 3 beds at 1200px and 400px).
- [x] Every plot stays inside the content width at 0, 1, 12, 100 and 1,000 notes at
      640px and 1200px (existing plot-fit test).
- [x] Nameplates on one screen row keep a two-tile gap (test with 9 long titles), and
      a plate hit picks the front plant.
- [x] A reload keeps the selection on its note; a note that left the vault takes the
      selection with it (test).
- [x] Ctrl-click opens a new tab; a click or Enter still opens in the active tab;
      Escape still closes the garden.
- [x] Xephyr walk: 40-note vault, light and dark, narrow window; nameplates whole,
      shelves balanced, roots and dimming correct.
- [x] `nix develop -c ./scripts/check.sh` green.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14: started on `task/M28-001-garden-polish`. Layout rewritten as chunks →
  shelves; `Spot.slot` dropped in favour of the fixed ISO pitch; nameplates widened to
  two tiles; `GardenView::clamp` replaced by `set`.
- 2026-12-14: Xephyr walk before the change: one full row per bed, `Lecture…` ×5,
  leaf slivers.
- 2026-12-14: Xephyr walk after: 4 beds on two shelves at 1200px, whole names,
  leafy referenced notes; narrow 660px window wraps to square 2×2 chunks; dark theme
  reads. Ctrl-click from the garden opened `Inbox` in a new tab beside `Garden`.
  Shots: `/tmp/opencode/garden-polish-{light,hover,dark,narrow,ctrl-tab}.png`.
- 2026-12-14: seen once, not reproduced: after opening a note from the Garden on a
  cold start, the Backlinks panel showed its empty state until the Backlinks tab was
  clicked again. Filed as M28-002, outside this task.
- 2026-12-14: the selection's wide nameplate is part of its click target
  (`Layout::selected_plate`, test `the_selections_wide_name_is_part_of_its_target_too`).
- 2026-12-14: `nix develop -c ./scripts/check.sh` green.

## Result

The Garden now fills the pane: small beds sit side by side on a shelf and wrap below,
plots on a shelf share a label line, nameplates name a note whole (up to two tiles,
the selection's name whole across the pane), leaves read at a glance, ctrl-click opens
a new tab, the wheel drops a stale hover, and a reload keeps the keyboard selection on
the same note. Model and encodings unchanged; `./scripts/check.sh` green.
