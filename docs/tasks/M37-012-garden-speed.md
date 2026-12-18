---
id: M37-012
title: The Garden opens at once (return, split, torn-off window) and Escape leaves it open
phase: M37
status: done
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

- [x] Returning to a loaded Garden tab starts no load unless the vault epoch moved.
- [x] A save, rename, move, delete, new note or external change moves the epoch and the next
      visit (or the visible Garden) reloads.
- [x] A torn-off Garden window opens loaded, with its pan, zoom and selection, and no load runs.
- [x] The first loaded frame does no layout on the UI thread.
- [x] Escape leaves the Garden tab open; it still drops a carried bed and ends arranging.
- [x] Before/after numbers recorded in PERFORMANCE.md Run 18 with the exact commands.
- [x] `./scripts/check.sh` passes.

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
- 2026-12-17 agent: baseline in the test profile (quiet host): every return to the tab, reload and
  torn-off window took 12.5 s (the whole load, repeated); first open 15.8 s.
- 2026-12-17 agent: opt build phases (`garden_load_phases`): the index work is about 40 ms and
  `Layout::compute` is 543 ms, 534 of it the placement search, on the UI thread.
- 2026-12-17 agent: vault epoch (`VaultEpoch` global, bumped by `reindex_links_if_visible`,
  `reload_tree`, `external_change` and the rescan), `ensure_garden`, layout computed in the load,
  `InitialTab::Garden` carrying the live view, Escape change; tests.
- 2026-12-17 agent: placement skips cells no later bed can use (BTreeSet first, 131.6 ms; flags
  beside the cell list, 34.7 ms); `the_fast_placement_picks_the_cells_the_plain_search_does`
  checked by hand against a deliberately wrong skip (it fails on round 8).
- 2026-12-17 agent: `Layout::rescaled` keeps cells and scales the wood: a zoom step 0.59 ms.
- 2026-12-17 agent: `./scripts/check.sh` green (922 tests); the Xephyr walk was not done (see Result).

## Result

The Garden opens at once and stays smooth on a large vault. Opt build, 5,000 notes in 100 folders
(PERFORMANCE.md Run 18 has the commands, runs and the rejected ideas):

| Measure | Before | After |
|---|---:|---:|
| `Layout::compute` (was on the UI thread after every load) | 543 ms | 34.4 ms, in the background |
| One zoom step (`garden_zoom`, was a full layout) | 543 ms | 0.59 ms |
| Return to the Garden tab | 565 ms | 2.9 ms |
| Tab dragged out into a new window: window built, Garden loaded | 574 ms | 9.7 ms |
| Reload in place after a save | 564 ms | 81 ms |
| First open, cold index | 1,210 ms | 719 ms |
| Frame (idle, pan, windy; shell is 0.95 ms of it) | not measured in opt | 1.6 ms |

What changed: `shell/garden.rs` (the epoch, `ensure_garden`, the load lays the world out,
`GardenView::carried`, `place` and `Layout::rescaled`, the Escape step), `shell/split.rs`, `mod.rs`
(`InitialTab::Garden`), `tabs.rs`, `sidebar.rs`, `tree.rs`, `editor.rs`, `palette.rs` (the epoch
hooks), tests in `tests/garden_tab.rs` and `garden.rs`, probes in `tests/garden_perf.rs` and
`garden.rs` (`#[ignore]`), DESIGN, PERFORMANCE Run 18, PLAN.

Limits: the epoch trusts the app's own hooks and the watcher; an edit on disk the watcher misses
(no watcher on the web build) shows on the next save or reload, not on a tab switch. The first
open still pays the cold index and one background load. `Layout::compute` is 34 ms at 100
folders (`shortcut:` on `place`). Not done: the Xephyr walk of a torn-off Garden window (the
headless tests cover the move, the first frame and the zoom), a release run on a real GPU, RAM.
`graphify . --update` was not run: `graphify-out/` lives in the main tree, not this worktree.

Follow-ups: [M37-013](M37-013-garden-arrange-relayout.md) (a bed carried in Arrange relays out per
cell step); [M37-011](M37-011-garden-canvas-view.md) is likely to close (the shell is 1.9% of a core).
