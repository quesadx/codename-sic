---
id: M37-008
title: Garden legend as an illustrated key
phase: M37
status: doing
depends_on: [M37-007]
branch: task/M37-008-garden-legend
---

## Goal

The Garden's Legend shows what the marks look like instead of naming them with colour
swatches: every row paints its mark with the Garden's own painter (the three flowers, a
leaf, a bloom, a gray plant, a bed, a tree, a pine, the roots) beside a name and one line of
meaning, the way the welcome guide's Garden step paints real beds and plants. The card is
shorter (nine rows against twenty-one), docks flush to the pane's top-right corner and no
longer carries a key list.

## Context

First of three Garden polish tasks asked for together: this one, the flowers
([M37-009](M37-009-garden-flowers.md)) and the wind ([M37-010](M37-010-garden-wind.md)).
Builds on [M37-007](M37-007-garden-light-and-plants.md) (palette, kinds, pines) and
[M36-003](M36-003-garden-world-polish.md) (the first Legend). DESIGN's Garden paragraph
describes the old card; its Rules section says shortcuts live in tooltips, the keymap and the
palette and that there are no cheat-sheet rows, which the old Moving and Arranging sections
broke. The painter is one 470-line function, so a picture of one mark would have to
paint a whole world; this task cuts it into pieces (a plant, a tree, a bed) that the world and
the Legend both call. The flowers' art and the wind change those same pieces afterwards.

## Scope

In: `garden.rs` (the painter's pieces, the Legend, its pictures), the welcome guide's
folded Legend chip, the Garden tests, DESIGN's Garden paragraph, PLAN.

Out: new flower art (M37-009), wind (M37-010), a new Garden setting, the Arrange mode itself,
a keys panel elsewhere (shortcuts stay in tooltips and the keymap), README screenshots.

## Acceptance criteria

- [x] The open Legend is nine rows: a painted picture, a name (foreground) and one
      muted line of meaning. The pictures come from the world's own plant, tree and bed
      pieces, graded by the hour like the world. No Moving or Arranging key rows.
- [x] The card docks flush to the pane's top-right corner with hairlines on its open sides,
      under one 32px bar: `Arrange` and a labelled `Legend` toggle cut by a full-height
      hairline. The toggle is a button with a label and a selected state; folded, the card is
      that bar alone. A short window scrolls the rows, never clips them.
- [x] Every row has an id and an accessible label (`Name - meaning`), so a test (and a
      screen reader) can read the key.
- [x] The world paints exactly as before the cut: a pinned-time Xephyr screenshot of the
      example vault is pixel-identical before and after (`compare -metric AE` is 0).
- [x] The welcome guide's folded Legend matches the real folded bar.
- [x] DESIGN's Garden paragraph describes the new card; the Legend no longer claims keys.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden
nix develop -c ./scripts/check.sh
```

UI: the app under a private nested Xephyr (display :161, `KSIC_*_DIR` in the scratchpad) on a
copy of `examples/vault` aged with `age-vault.sh`, `garden_time` pinned to `day`; the Legend
folded and open, dark and light, at the default and the minimum window; the world before and
after the cut compared by image diff.

## Log

- 2026-12-17 agent: started. The main tree held uncommitted raised-button work (12 files,
  not mine); the user said to commit everything, since it is past work, so it went in as its
  own commit (`cdba114`) before this task's first.
- 2026-12-17 agent: baseline in the real app (dark, `day`, 1200x800): the open Legend is a
  590px card of 21 text rows with 8px swatches (`Kind` has none) and floats 16px off the
  edges, against DESIGN's flush docked popovers; the Moving and Arranging sections are a key
  cheat sheet (DESIGN: none).

- 2026-12-17 agent: the cut. `paint` is now `Wood`, `Soil`, `Shadows` and `Plants` (a new
  child module `garden/marks.rs`) that the world and the Legend both stamp; `Stand` carries
  the plant's lean so a picture can stand upright. Pixel check, same binary state before
  and after, dark, `day`, 1200x800: `compare -metric AE` over the left 850x800 and the lower
  350x690 (everything but the Legend's corner) is 0 and 0.
- 2026-12-17 agent: the Legend. Baseline is a 590px card of 21 text rows; now nine rows of a
  picture, a name and one muted line, 410px, flush in the corner. Pictures are canvases that
  call the same pieces (`Specimen`, `legend.rs`), graded by the hour. Dropped on purpose:
  the Moving and Arranging key sections (DESIGN forbids cheat-sheet rows; `Arrange` keeps its
  `(M)` tooltip) and the Grass row (one tuft per note is scenery); Plant and Flower split so
  that "taller if longer" and "picked by name" each get a picture. Say so if the key list
  should come back, it would be a separate panel, not rows in this card.
- 2026-12-17 agent: Xephyr 640x480 (the minimum window, sidebar open): the card is capped to the
  pane and its rows scroll under the pinned bar with the wheel; the world behind does not
  pan. Light theme and the welcome guide's Garden step checked (the miniature's folded
  bar matches the real one). `cargo fmt` also reflowed one line of `theme.rs` from the
  committed button work (the gate runs `fmt --check`).
- 2026-12-17 agent: gate on `c25c154` (the last code commit): `./scripts/check.sh` green, 901
  tests run, 901 passed, 16 skipped; clippy, web build, machete, deny, task board pass; the
  10 audit warnings are the existing warn-only advisories (`Cargo.lock` untouched).

## Result

The Garden's Legend is an illustrated key. Nine rows (plant, flower, leaf, bloom, gray,
roots, bed, tree, pine) each show the mark painted by the world's own pieces beside a name
and one line of meaning; the card docks flush in the pane's top-right corner under a bar of
`Arrange` and `Legend`, folds to that bar, and scrolls its rows in a short window. The
painter itself is now four pieces the world and the Legend share, and the cut changed no
pixel of the world.

Evidence: 2 new Garden tests (every row's label and height, the corner docking, no key
rows) and the updated toggle test; 901 workspace tests, clippy `-D warnings` and
`./scripts/check.sh` green; Xephyr dark and light, the minimum window with the wheel, and the
welcome step; the before and after world is pixel-identical.

Limits: the pictures are only as good as the marks, which M37-009 redraws; the Moving and
Arranging key lists are gone from the card (shortcuts stay in tooltips and the keymap); the
card covers most of a 640px pane when the sidebar is open.

Follow-ups: [M37-009](M37-009-garden-flowers.md) (the flowers) and
[M37-010](M37-010-garden-wind.md) (the wind) are next.
