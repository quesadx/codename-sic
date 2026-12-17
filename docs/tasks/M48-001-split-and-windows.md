---
id: M48-001
title: Split view and multiple windows from tab drag
phase: M48
status: done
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

- [x] Dragging a tab to the left/right side splits the content area into two panes.
- [x] Dragging the split tab back merges it into the main strip; dropping a main tab
      on an existing split swaps them.
- [x] Dragging a tab outside the window opens a new window with that tab, keeping
      unsaved note edits.
- [x] Both panes are usable; focused-pane save/preview/find/close/drawing keys act on
      the pane that holds focus.
- [x] Split panes persist and restore from workspace.json.
- [x] Multi-window close and quit guard unsaved work in every open window.
- [x] Drag preview and drop overlay animate only through `motion.rs`; no per-move
      shell re-render when the drop zone does not change.
- [x] `./scripts/check.sh` passes.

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
- 2026-12-16 agent: implemented split view, tab drag preview and drop overlay
  (`motion.rs::fade_enter`, `overlay_enter`), split/merge/swap, persisted `split`
  workspace entry, focused-pane actions (save, preview, source, find, close,
  drawings, views), tab context-menu fallbacks, tear-off windows preserving unsaved
  `NoteView`s with re-bound editor subscriptions, and cross-window close/quit guards
  (`ShellWindows` registry). Added 12 UI tests in `tests/split_windows.rs` and a bounds
  unit test. After rebasing onto M47, a PDF file tab renders and settles in
  either pane (`pdf_content_for`, `settle_pdf` covers both panes).
- 2026-12-16 agent: UI evidence under private Xephyr `:177` (1440×900, X11,
  `KSIC_*_DIR` in `/tmp/opencode`, temporary vault with alpha/beta/gamma): dragged
  `alpha` to the right half (preview chip and accent-outlined right half visible),
  dropped to show main beta/gamma tabs beside split alpha; then dragged beta tab
  outside left and saw a second 1200×800 ksic window showing beta while the source
  kept gamma main and alpha split; workspace.json persisted the split. Screenshots in
  `/tmp/opencode/m48-*.png`. Logs clean apart from the pre-existing fontdb/xinput
  warnings and Mesa DRI3 note. Also verified drop-zone animation and multi-window
  quit/close guard behavior through tests.
- 2026-12-16 agent: `nix develop -c cargo fmt --all`, clippy `-D warnings` clean;
  `nix develop -c ./scripts/check.sh` all checks passed (fmt, clippy including
  wasm, nextest, doctests, machete, deny, audit warnings only, task board, TLS/file
  policy). Rebased onto M47's PDF viewer; `pdf` and `split_windows` tests pass and
  the full check was rerun. `/graphify . --update` attempted but skipped: no LLM API
  key in the environment (graphify-out is untracked).

## Result

Shipped M48-001: dragging a tab to the left/right third of the content area opens
one split pane (fixed equal halves, full-height hairline, own single-tab strip) and
keeps the tab in the shared tab list so watcher/save/workspace paths still see it.
Dropping a main tab on a split swaps, dropping the split tab back on the main pane
merges, and dropping any tab outside the window tears it off into a new window with
its unsaved note buffer intact (drawings flush first; views rebuild from entry).
Tab context menus offer the same actions without a pointer drag. Split state persists
in `workspace.json`; torn-off windows do not overwrite the original window's workspace.
Cross-window quit guards dirty notes/event drafts/drawings in every window; window
close guards only its own. Drag moves repaint only when the drop target changes;
layout changes only on drop; previews animate through `motion.rs`.
