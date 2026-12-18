---
id: M37-013
title: Carrying a bed in Arrange relays the world out once per cell step
phase: M37
status: todo
depends_on: [M37-012]
branch: ""
---

## Goal

Dragging a bed across a large garden stays as smooth as a pan: a step from one cell to the next
no longer searches the cells of every other bed again.

## Context

[M37-012](M37-012-garden-speed.md) cut `Layout::compute` from 543 to 34.7 ms for 5,000 notes in
100 folders and made a zoom keep the cells it had chosen. `garden_carry` still calls
`relayout`, which runs the whole placement each time the bed enters a new cell, because the
carried bed's saved cell changed. At 100 folders that is about 35 ms a step (26 ms of it the
search for the unsaved beds' cells, which land on the same cells again). A garden of a few dozen
folders is under 10 ms and needs nothing.

## Scope

In: when a carried bed moves, keep every other bed's cell unless the move frees or takes a
cell one of them was bumped for (the bed's old and new claim), and test the result against
`place_reference`. Measure with `garden_load_phases` and a headless carry.

Out: anything painted, the saved file format, the first-load layout.

## Acceptance criteria

- [ ] A cell step during a carry on the 100-folder fixture costs under 10 ms (opt build).
- [ ] The cells after a carry are the cells a full placement would give (a test compares them).
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden
nix develop -c cargo test -p app-ui --lib garden_load_phases -- --ignored --nocapture
```

## Log

- 2026-12-17 agent: filed by M37-012.

## Result

Filled when done.
