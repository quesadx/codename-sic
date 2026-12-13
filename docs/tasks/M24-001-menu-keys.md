---
id: M24-001
title: Top menus by keyboard
phase: M24
status: done
depends_on: []
branch: task/M24-001-menu-keys
---

## Goal

The File / View / Settings menus were pointer-only (`hardening.md`, M24).

## Scope

In: F10 opens the File menu; Up/Down move a row highlight (wrapping), Left/Right switch
menu, Enter runs the row, Escape or F10 closes. Out: the kit popup menu (its items are
`Action`s; ours are closures over `Shell`, so adopting it is a rewrite, not a swap),
submenus, type-ahead, the calendar Day panel (M24-003).

## Acceptance criteria

- [x] Every menu is reachable and operable with no pointer.
- [x] `cargo test -p app-ui --lib` and `scripts/check.sh` green.

## Log

- 2026-12-13 agent: kit 0.13's `PopupMenu` has arrow traversal but takes `Action`s; kept
  the hand-built panel (the plan's fallback). `top_menu_item` became `Shell::menu_item`,
  which registers each enabled row's action for Enter.

## Result

Done. Test: `the_top_menu_works_by_keyboard`. F10 is hardcoded in the shell key handler,
like Escape, not in the keymap. Not covered: a Xephyr walk this round.
