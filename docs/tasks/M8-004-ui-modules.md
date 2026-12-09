---
id: M8-004
title: Modular UI and chrome polish
phase: M8
status: done
depends_on: [M8-003]
branch: task/M8-004-ui-modules
---

## Goal

Make `app-ui/src/shell.rs` navigable by splitting the shell into one module per UI
region, give the chrome a small panel model so regions can be hidden and the sidebar
moved, and finish the consistency pass: no keyboard-hint copy, right-click menus on the
list surfaces, one top bar plus tabs instead of a stacked note header.

## Context

`shell.rs` was ~12k lines: state, actions, every render region and the tests in one
file. The user asked for VS Code-like modularity (regions that can be moved and enabled
or hidden), a consistent look, no shortcut hints, context menus, and removal of the
extra bar under the tabs.

The pinned `gpui-kit 0.11.0` already ships `menu::ContextMenuExt`; no dependency change
was needed. The design remains the flat, hairline, one-accent language in
[docs/DESIGN.md](../DESIGN.md).

## Scope

In:

- Split the shell by region: `top_bar`, `sidebar`, `tabs`, `content`, `status_bar`,
  `palette`, `calendar`, `projects`, `editor`, `tasks`, `panes`, `commands`, `layout`,
  `rows`, `format`, `render`, plus `mod` (state and wiring) and `tests`.
- A `layout` module owns chrome visibility and the sidebar side. View menu toggles the
  sidebar and status bar and moves the sidebar left/right; the choice persists beside
  the zoom state.
- Remove the 34px note header: the Raw/Preview control moves to the right end of the
  tab strip; conditional messages stay as inline banners.
- Remove every keyboard-hint line and menu shortcut column. Keybindings still work.
- Right-click menus: note rows, task rows, project rows, project cards, backlink rows,
  the tab strip, calendar day cells and events.
- Keep the design tokens; no new dependency, no GPUI outside `app-ui`.

Out:

- A full dock/tear-off system, drag-reorder of tabs, panel search, or new keybindings.
- Tab safety, save and quit rules (M8-002).

## Acceptance criteria

- [x] `shell.rs` is replaced by a `shell/` module tree; every render region is in its
      own file and no file carries the whole shell.
- [x] Sidebar and status bar can be hidden from View and the sidebar can sit left or
      right; the layout survives a restart.
- [x] No visible keyboard shortcut hint remains (pane hints, menu shortcut column,
      mode labels, empty states).
- [x] Right-click menus work on note/task/project/backlink rows, the tab strip and
      calendar entries, with the same actions as the row's click/keyboard path.
- [x] The note header bar is gone and the Raw/Preview control lives in the tab strip.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
      pass, with X11 evidence recorded.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m8-004-config \
  env -u WAYLAND_DISPLAY nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m8-003-vault
nix develop -c ./scripts/check.sh
```

Record: module tree, hidden sidebar/status bar, right sidebar, right-click menus,
single-bar tab/editor layout and the absence of hints.

## Log

- 2026-12-08 agent: branch `task/M8-004-ui-modules`; scope set from the user's request.
- 2026-12-08 agent: mechanical split first (`shell/` with 18 files, `mod.rs` holds only
  wiring and state); `cargo check` and the existing 120 tests stayed green.
- 2026-12-08 agent: added `layout` state (`sidebar`, `status_bar`, `sidebar_side`) with
  a persisted `layout` file next to `zoom`; View menu entries for both panels and the
  side toggle. Removed the note header: the mode control is now a tab-strip suffix and
  message/conflict/pending-replace rows stay as conditional banners. Removed every hint
  line, mode shortcut text and menu shortcut column. Added `ContextMenuExt` menus on
  note/task/project/backlink rows, project cards, tab strip and calendar day/event.
- 2026-12-08 agent: tests updated to the tab-strip dirty dot and active path; added
  layout menu, right-sided drag and layout round-trip coverage. `cargo test -p app-ui`
  122 passed; `./scripts/check.sh` passed (fmt, clippy, nextest, doctests, machete,
  deny, audit, dependency policy).
- 2026-12-08 agent: X11 evidence (`DISPLAY=:0`, `env -u WAYLAND_DISPLAY`):
  `sic-m8-004-start.png` (one top bar plus tab strip, `Raw` in the strip, no note
  header), `sic-m8-004-menu.png` (note-row context menu),
  `sic-m8-004-view.png` (View menu without shortcut hints, panel toggles),
  `sic-m8-004-right.png` (sidebar on the right), `sic-m8-004-nosidebar3.png`
  (sidebar hidden), `sic-m8-004-restart.png` (hidden/right layout persisted),
  `sic-m8-004-tabmenu.png` (tab menu), `sic-m8-004-calenmenu.png` (calendar day menu),
  `sic-m8-004-final-left.png` (full-width single-bar layout).

## Result

Done. `shell.rs` is now a `shell/` module tree with region-sized files (largest render
module: calendar, 1248 lines; state and wiring: 906; tests: 4780). Chrome is arranged
through a small persisted layout model: the View menu shows or hides the sidebar and
status bar and moves the sidebar between edges. The note header row is gone; Raw/Preview
lives at the end of the tab strip. All on-screen shortcut hints and the menu shortcut
column are removed while every binding still works. Right-click menus are wired to the
main list and calendar surfaces. No dependency change, no GPUI outside `app-ui`, no
token change.
