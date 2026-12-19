---
id: M61-018
title: The first frame's element tree: 400 elements, 1.3 MB of arena
phase: M61
status: todo
depends_on: [M61-009]
branch: ""
---

## Goal

Cut the idle `RssAnon` that the first frame leaves behind in GPUI's element arenas, the largest
single item of our own 9.3 MB that is not the driver.

## Context

RAM.md Run 17: a patched `gpui-pre` printing the arena at each clear shows 400 elements and 501,624
bytes (about 1.25 KB each) for the Home view's frames and 0.82 MB at the first frame's peak; the
touched arena pages (824 KB and 492 KB of two 1 MB chunks) stay resident for the life of the process.
Taffy's node vectors add 0.62 MB and SQLite's page cache 0.77 MB of the idle heap. `Div` plus `Style`
is GPUI's size; fewer or lighter elements is the only lever without a GPUI patch.

## Scope

In:

- Count elements per top-level region of the first frame (top bar, tab strip, sidebar, Home, status
  bar) and remove or defer what is not needed to show it (rows below the fold, hidden panels, menus).
- Whether the arena's first-frame peak can be smaller than its steady frame (the first frame builds
  more than later ones).
- Re-measure idle `RssAnon`, start and CPU with `scripts/perf.sh 5`.

Out: visible behaviour; GPUI patches (a `gpui-pre` change needs a decision record).

## Acceptance criteria

- [ ] A per-region element count for the first frame, recorded.
- [ ] Idle `RssAnon` before and after, medians of 5; start time not slower than noise.
- [ ] `./scripts/check.sh` passes.

## Log

## Result
