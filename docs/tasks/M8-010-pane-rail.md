---
id: M8-010
title: Window-edge pane rail
phase: M8
status: done
depends_on: [M8-007]
branch: task/M8-010-pane-rail
---

## Goal

Replace the sidebar's 34px horizontal pane toolbar and the Notes header create
buttons with one 34px vertical rail on the window edge: New note and New folder at the
top, a hairline, then the six pane options (Notes, Tasks, Agenda, Calendar, Projects,
Links). It follows the sidebar when View moves it to the right and disappears with the
sidebar. This returns the sidebar's top row to the pane list and gives pane switching a
stable home while the calendar or a project owns the content.

## Context

- Built as a design pass on top of M8-007's folder tree; the layout is recorded in
  [DESIGN.md](../DESIGN.md#structure) under Structure.
- The old rail candidates: a 34px horizontal toolbar inside the sidebar
  (`sidebar-tabs`) and `notes_toolbar` in the tree. Both are removed.
- The kit's ghost-button hover/active tokens default to a neutral gray that no longer
  matches the palette; they now take `list_hover`/`list_active` so the selected pane
  reads as the DESIGN "active" role (`#363a43`) and hover as `#2b2e35`.
- The kit does not bundle Lucide `folder-plus`; the app serves its own `icons/folder-plus.svg`
  so New folder is not mistaken for the Projects pane's folder icon.

## Scope

In:

- `sidebar.rs`: `rail()` and the shared `rail_cell`; `pane_tool` returns an
  `AnyElement`; create actions move into the rail with their existing palette modes.
- `render.rs`: place the rail outside the sidebar on the window edge, keeping the
  sidebar's outer edge as the resize handle.
- `tree.rs`: delete the Notes header toolbar.
- `theme.rs`: ghost hover/active tokens follow the palette rows.
- `lib.rs` + `assets/icons/folder-plus.svg`: serve the icon.
- `tests.rs`: rail geometry in the drag tests plus a rail order/create-action test.
- `docs/DESIGN.md`: structure and icon rules.

Out:

- Keyboard focus or arrow navigation inside the rail; panes stay reachable from the
  palette and View menu.
- Pane behavior, tab behavior, save/quit rules, dependencies, and the sidebar's
  160–480px clamp.

## Acceptance criteria

- [x] A 34px rail sits on the sidebar's outer window edge, before a left sidebar and
      after a right sidebar; its inner edge is a hairline.
- [x] New note and New folder stack above a 1px divider, then the six pane cells; the
      two create buttons open `NewNote` and `NewFolder` palettes.
- [x] The active pane cell is filled with the palette's active token, the others take
      the hover token; every cell keeps its label/info tooltip and aria state.
- [x] No vault open hides the rail; hiding the sidebar hides it too.
- [x] The Notes header toolbar is gone and the tree starts at the pane list.
- [x] Tests cover rail width/order, both create actions and both sidebar sides.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

X11 evidence at 1200×798: `/tmp/opencode/rail-10.png` (default),
`/tmp/opencode/rail-hover2.png` (hover fill), `/tmp/opencode/rail-tip2.png`
(tooltip inside the window), `/tmp/opencode/rail-right.png` (sidebar on the right).

## Log

- 2026-12-09 agent: branch `task/M8-010-pane-rail`; rail, theme tokens, icon, tests and
  DESIGN.md implemented and inspected under X11 at 1200×798 (left and right sidebar,
  hover fill, tooltip). `cargo test -p app-ui` 148 passed.
- 2026-12-09 agent: verification: `nix develop -c cargo test -p app-ui` 148 passed;
  `nix develop -c ./scripts/check.sh` passed (fmt, clippy `-D warnings`, nextest 397,
  doctests, machete, deny, audit, dependency policy). No dependency or keybinding
  change.

## Result

Done. Pane switching and the two create actions now share one 34px rail on the
sidebar's outer window edge instead of a horizontal sidebar row plus a Notes header.
The rail follows the sidebar to the right edge and hides with it; the active cell uses
the palette's active fill, every cell keeps its tooltip, and the kit's ghost tokens now
match the palette rows. The Notes tree starts directly at the list. Cost: with the
sidebar visible the content pane gives up 34px of width; at the 640px minimum the tree
starts 34px narrower than before. No keyboard navigation inside the rail, by design;
panes remain reachable from the palette and View menu.
