---
id: M37-012
title: The Garden opens at once (return, split, torn-off window) and Escape leaves it open
phase: M37
status: doing
depends_on: [M37-010]
branch: task/M37-012-garden-speed
---

## Goal

The Garden is on screen the moment its tab is: no "Loading garden…" when you return to the tab,
when it sits in a split pane, or when you drag it out into a new window; a first open pays one
background load and the first frame after it paints, not lays out. Escape no longer closes the
Garden tab (it still steps back out of a carried bed and of arranging).

## Context

Measured on this host before any change (PERFORMANCE.md Run 18): every return to the Garden tab,
every reload and every torn-off window repeats the whole load (`pane_index` opens the index and
rescans the vault, then summaries, edges, `Garden::build`), and the first frame after it lays the
world out on the UI thread (`Layout::compute`) before it paints. A torn-off window starts a fresh
`GardenView`, so it pays all of it again and shows "Loading garden…" meanwhile.

## Scope

In: one vault-change epoch (an app global) so a loaded Garden reloads only when something it
shows changed; the layout computed with the load, off the UI thread; the live `GardenView`
carried into a torn-off window and back if the window fails to open; Escape no longer closes
the tab; tests; PERFORMANCE.md Run 18; DESIGN.

Out: the Garden as its own cached view entity (M37-011), anything painted, the wind model.

## Acceptance criteria

- [ ] Returning to a loaded Garden tab starts no load unless the vault epoch moved.
- [ ] A save, rename, move, delete, new note or external change moves the epoch and the next
      visit (or the visible Garden) reloads.
- [ ] A torn-off Garden window opens loaded, with its pan, zoom and selection, and no load runs.
- [ ] The first loaded frame does no layout on the UI thread.
- [ ] Escape leaves the Garden tab open; it still drops a carried bed and ends arranging.
- [ ] Before/after numbers recorded in PERFORMANCE.md Run 18 with the exact commands.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden
nix develop -c cargo test -p app-ui --lib garden_open_cost -- --ignored --nocapture
nix develop -c cargo test -p app-ui --lib garden_load_phases -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-17 agent: start. Worktree `../codename-sic-garden-speed`; the user's uncommitted edits to
  `garden/flowers.rs` and `garden/marks.rs` stay in the main tree, untouched.

## Result

Filled when done.
