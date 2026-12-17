---
id: M48-001
title: Split view and multiple windows from tab drag
phase: M48
status: doing
depends_on: []
branch: task/M48-001-split-and-windows
---

## Goal

Drag a tab to the left or right side of the content area to show two tabs side by
side in one window, and drag a tab outside the window to open it in a new window.
The drag gesture stays on the existing 150 ms ease-out motion figure and never
re-lays out the shell per pointer move.

## Context

[ARCHITECTURE.md](../ARCHITECTURE.md) shell layout, tabs and workspace state;
[DESIGN.md](../DESIGN.md) tabs, drag feedback and Motion.

## Scope

In:

- One split pane at a time, left or right of the main pane. The dragged tab moves
  into the split pane; its strip leaves the main strip and the split pane shows
  its own single-tab strip. Dropping a main tab on the split pane swaps the two
  tabs. Dropping the split tab back on the main pane merges it back into the main
  strip. Dragging any tab outside the window tears it off into a new window.
- Both panes edit notes, drawings, views and files; actions (save, preview, source,
  find, close tab, close split, drawing tools) follow the focused pane.
- Split state persists in `.ksic/workspace.json` (`split` entry and side), with old
  workspaces still loading unchanged.
- Multi-window safety: closing a window guards only its own dirty tabs; quitting
  guards dirty tabs across all windows. A torn-off note keeps its unsaved buffer
  and editor state.
- Drop-zone and tab drag previews use `motion.rs` (150 ms ease-out) with reduced
  motion settling immediately.

Out:

- Resizable split divider and more than two panes.
- Restoring multiple windows on restart (the disposable workspace file records one
  window's tabs and split, as before).
- Dragging a tab onto an existing other ksic window (only tear-off creates a window).

## Acceptance criteria

- [ ] Dragging a tab to the left/right side splits the content area into two panes.
- [ ] Dragging the split tab back merges it into the main strip; dropping a main tab
      on an existing split swaps them.
- [ ] Dragging a tab outside the window opens a new window with that tab, keeping
      unsaved note edits.
- [ ] Both panes are usable; focused-pane save/preview/find/close/drawing keys act on
      the pane that holds focus.
- [ ] Split panes persist and restore from workspace.json.
- [ ] Multi-window close and quit guard unsaved work in every open window.
- [ ] Drag preview and drop overlay animate only through `motion.rs`; no per-move
      shell re-render when the drop zone does not change.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

UI: run under the Xephyr recipe in README.md and record what was observed.

## Log

- 2026-12-16 agent: started; branch created. Plan: one single-tab split slot
  (`split: { tab, side }` pointing into the existing tab list so all shell-wide
  paths keep seeing it), focused-pane action routing, drag payload on tab items,
  tear-off opens a Shell adopting the moved tab, and a small window registry for
  cross-window quit checks.

## Result

Filled when done.
