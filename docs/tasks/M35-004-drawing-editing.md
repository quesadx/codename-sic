---
id: M35-004
title: Drawing: selection, pen, text, style, undo
phase: M35
status: done
depends_on: [M35-003]
branch: "task/M35-004-drawing-editing"
---

## Goal

Select, move, resize, multi-select and box-select; the pen tool; text; colour, stroke and fill; undo and redo;
duplicate and delete. The full everyday set for sketching.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- Select tool with handles, shift-click, box select, arrow-key nudge.
- Pen with point thinning; text through a one-line input; style bar.
- Undo and redo, duplicate, delete, select all, default key bindings.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [x] Every action reachable by keyboard and by pointer.
- [x] View-model tests under `#[gpui_kit::test]`.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: most of this scope landed with M35-001 (the `Editor` state machine: select, move,
  resize by handles, shift-click, box select, pen with point thinning, text flow, duplicate, delete,
  nudge, restack, style, undo) and M35-003 (toolbar, style bar, text input). This task closed the gap
  with shell-level tests that drive them through real key presses and button clicks, and verified them
  in the Xephyr run (pointer draw of every tool, text, pen, arrow-key nudge). Keys are handled by the
  drawing tab itself rather than the configurable keymap: they are plain letters that only apply while
  a drawing has focus. A redo does not reselect what it restored (noted, not needed yet).

## Result

Every action is reachable by keyboard and by pointer; 12 drawing view-model tests plus the editor's 49.
