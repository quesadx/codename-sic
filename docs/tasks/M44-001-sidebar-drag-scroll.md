---
id: M44-001
title: Sidebar drag-to-move and fluid scrolling
phase: M44
status: doing
depends_on: []
branch: "task/M44-001-sidebar-drag-scroll"
---

## Goal

The Notes tree scrolls with the app's one smooth-wheel figure and stays light per
frame, and notes, drawings, files and folders can be dragged onto a folder or the
vault root to move them. Grabbing a row lifts a bordered popover preview on the
app's 150 ms ease-out entrance, the source row dims, and a valid folder target
gets an accent focus outline; dropping reuses the existing link-rewriting move.

## Context

`app-ui/src/shell/tree.rs` renders the tree with `v_virtual_list`, whose scroll
claim stops wheel events before the outer `motion::smooth_wheel` listener, so wheel
steps jump instead of gliding. Rows also carry per-row context-menu wrappers and a
dynamic virtual-list measurement pass. Drag/drop uses GPUI's active drag
(`on_drag`, `on_drag_move`, `on_drop`) with the existing `move_entry` / `retarget`
path; docs/DESIGN.md Motion and Structure describe the result.

## Scope

In:

- Replace `v_virtual_list` in the Notes tree with a fixed-row virtualized list on a
  plain scroll container so `motion::smooth_wheel` reaches the same element, with
  only the visible rows built and positioned by row height.
- Move the tree's context menu to the list wrapper (rows record their target); keep
  note/folder right-click selection and every existing menu action.
- Drag any tree row (note, drawing, file, folder) onto a folder row or the list's
  empty area/root; valid target highlight; invalid targets (same folder, folder
  into itself/descendant) refuse without moving; drop invokes the existing
  background move and reports refusal/success as the bottom-right notice.
- Drag preview row on popover fill with a 1px border, lifted on the 150 ms ease-out
  entrance; source row dims; cursor is closed-hand while valid, not-allowed when
  no drop is possible.
- Tests: tree wheel glides and the smooth-scroll toggle disables it; drag moves a
  note into a folder, moves to root, refuses self/descendant/dirty; existing tree,
  menu, virtualization and animation tests stay green.
- Docs: DESIGN.md sidebar, Motion and drag preview; ARCHITECTURE.md if needed.
- `./scripts/check.sh` passes.

Out:

- Reordering rows within a folder; copying; OS file drags; tab drag-reorder;
  moving calendar files, `.ksic` or other hidden entries.

## Acceptance criteria

- [ ] Tree wheel steps glide on the app's 150 ms ease-out figure and follow
      View > Smooth scrolling; touchpad precise scrolling passes through.
- [ ] Only rows in view are built, and per-frame row work no longer includes a
      per-row context-menu wrapper or the dynamic-list measurement pass.
- [ ] Dragging a tree row onto a folder or root area moves it, rewriting links and
      remapping open tabs through the existing move; invalid targets do nothing.
- [ ] The drag preview lifts on the shared motion figure and a valid folder target
      is visibly highlighted; right-click menus and keyboard selection unchanged.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Xephyr walk of the tree: glide a wheel step on a long tree, drag a note onto a
folder and to the root, try dragging a folder onto itself and a note onto its own
folder, and record the observation.

## Log

- 2026-12-16 agent: started; branch created. Diagnosed the tree scroll jump:
  `v_virtual_list` claims the wheel and stops bubble propagation before the outer
  `smooth_wheel` listener, so the glide never runs.

## Result

Filled when done.
