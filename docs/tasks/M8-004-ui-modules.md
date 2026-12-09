---
id: M8-004
title: Modular UI and chrome polish
phase: M8
status: doing
depends_on: [M8-003]
branch: task/M8-004-ui-modules
---

## Goal

Make `app-ui/src/shell.rs` navigable by splitting the shell into one module per UI
region, give the chrome a small panel model so regions can be hidden and the sidebar
moved, and finish the consistency pass: no keyboard-hint copy, right-click menus on the
list surfaces, one top bar plus tabs instead of a stacked note header.

## Context

`shell.rs` is ~12k lines: state, actions, every render region and the tests in one file.
The user asked for VS Code-like modularity (regions that can be moved and enabled or
hidden), a consistent look, no shortcut hints, context menus, and removal of the extra
bar under the tabs.

The pinned `gpui-kit 0.11.0` already ships `menu::ContextMenuExt`; no dependency change
is needed. The design remains the flat, hairline, one-accent language in
[docs/DESIGN.md](../DESIGN.md).

## Scope

In:

- Split the shell by region: `top_bar`, `sidebar`, `tabs`, `content`, `status_bar`,
  `palette`, `calendar`, `projects`, `editor`, `tasks`, `layout`, `rows`, `format`,
  `helpers`, plus `mod` (state and wiring) and `tests`.
- A `layout` module owns chrome visibility and the sidebar side. View menu toggles the
  sidebar and status bar and moves the sidebar left/right; the choice persists beside
  the zoom state.
- Remove the 34px note header: the Raw/Preview control moves to the right end of the
  tab strip; conditional messages stay as inline banners.
- Remove every keyboard-hint line and menu shortcut column. Keybindings still work.
- Right-click menus: note rows, task rows, project rows, backlink rows, tabs, calendar
  day cells and events.
- Keep the design tokens; no new dependency, no GPUI outside `app-ui`.

Out:

- A full dock/tear-off system, drag-reorder of tabs, panel search, or new keybindings.
- Tab safety, save and quit rules (M8-002).

## Acceptance criteria

- [ ] `shell.rs` is replaced by a `shell/` module tree; every render region is in its
      own file and no file carries the whole shell.
- [ ] Sidebar and status bar can be hidden from View and the sidebar can sit left or
      right; the layout survives a restart.
- [ ] No visible keyboard shortcut hint remains (pane hints, menu shortcut column,
      mode labels, empty states).
- [ ] Right-click menus work on note/task/project/backlink rows, tabs and calendar
      entries, with the same actions as the row's click/keyboard path.
- [ ] The note header bar is gone and the Raw/Preview control lives in the tab strip.
- [ ] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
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

## Result

In progress.
