---
id: M37-014
title: A bed that grows into a neighbour moves only what is in its way, and nothing slides
phase: M37
status: done
depends_on: [M37-012]
branch: task/M37-014-grown-bed
---

## Goal

When notes are created and an arranged bed (the root one, say) grows over the cell of another,
exactly the beds in its way move, each to the nearest free cell, no bed nobody clashes with is
bumped, and the rest of the world stays where it is on screen.

## Context

`place` set the saved beds one at a time in listing order, and a bed that gave way took the nearest
cell free of the beds *already placed*. With the root bed (listed first) grown over `b`, `b` landed
on the tile `c` was saved on, so `c`, which nobody had touched, was bumped too (a chain, shown by the
first test of this task: `c` went from (6,0) to (7,1)). And a reload moved the world's origin when
the left-most bed grew, so every bed slid on screen (48 px in the test).

## Scope

In: `place` in three steps (the placed beds claim their cells, the biggest first; each bed set aside
takes the nearest free cell with every kept bed already held; the unplaced beds go as before),
the reference search in the tests brought to the same rule, `GardenView::set` keeping the world still
on a reload, DESIGN, tests.

Out: writing the displaced cell to `garden.json` (the file keeps what the user arranged; the bed goes
home if the notes go), a notice for a moved bed, anything painted.

## Acceptance criteria

- [x] The root bed grown over a neighbour keeps its cell; only that neighbour moves; the beds beyond
      it stand where they were put (unit test, and a shell test that creates the notes and reloads).
- [x] Of two saved beds on one spot the bigger stays whatever the listing order.
- [x] Over 30 random gardens no two beds overlap and a bed nobody clashes with never moves.
- [x] The fast search still picks the cells the plain one does (`place_reference`, same three steps).
- [x] A reload that moves the world's origin leaves every bed where it was on screen, and the pan's
      goal moves with it.
- [x] The placement and a zoom step cost what they did (opt: 34.6 ms and 0.60 ms; PERFORMANCE Run 19).
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden
nix develop -c cargo test -p app-ui --lib garden_load_phases -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-17 agent: `a_root_bed_that_grows_into_a_neighbour_moves_only_that_neighbour` failed on the
  old code (`c` bumped to (7,1)); `a_reload_that_grows_the_leftmost_bed...` failed with the world 48 px
  to the right.
- 2026-12-17 agent: `Placer` (claims, reaches, dead cells) with the three steps; both tests pass; the
  random-garden invariants and the equivalence with the plain search pass over 30 rounds.
- 2026-12-17 agent: opt `garden_load_phases`: `Layout::compute` 34.6 ms, `rescaled` 0.60 ms, unchanged.

## Result

A grown bed no longer chains: the beds that clash set themselves aside, the beds that stayed hold
their cells first, and a bed set aside takes the nearest free cell round the one it was given. The
bigger bed keeps a contested cell (a stateless guess: the bed that grew is usually the bigger of
the two). A reload keeps the picture still when the world's origin moves. The displaced cell is not
saved: it is the same on every load, the file keeps the user's intent, and arranging any bed
afterwards saves every bed where it stands, as before.

Limits: which of two clashing beds is "the one that grew" is a guess, because the file stores cells
only; a small bed that grows over a much bigger one is the one that moves. No notice says a bed
moved. Not done: a Xephyr walk of creating a note into an arranged garden.
