---
id: M24-002
title: Sidebar splitter by keyboard
phase: M24
status: done
depends_on: []
branch: task/M24-002-splitter-keys
---

## Goal

PRODUCT promises keyboard-first; the sidebar width was pointer-only
(`hardening.md`, M24).

## Scope

In: a focusable splitter in `app-ui/src/shell/sidebar.rs` with Left and Right stepping the
width through `set_sidebar_width` (already clamped and persisted), plus its test.
Out: the top menus (M24-001) and the calendar Day panel (M24-003).

## Acceptance criteria

- [x] The splitter is a tab stop; Left/Right move the edge by 1 rem in the arrow's
      direction, whichever side the sidebar is on, clamped at min and max.
- [x] `cargo test -p app-ui --lib` and `scripts/check.sh` green.

## Log

- 2026-12-13 agent: removes the `shortcut: pointer-only resize` comment.

## Result

Done. `Shell::sidebar_split` is a tab-stop focus handle tracked by the resize handle; the
arrows call `set_sidebar_width`, so clamping and persistence are the drag's. Test:
`the_sidebar_splitter_resizes_by_arrow_key_and_clamps`. Not covered: the Tab traversal
order itself (the test focuses the handle directly) and the right-side sidebar's
inverted arrows; no Xephyr walk this round.
