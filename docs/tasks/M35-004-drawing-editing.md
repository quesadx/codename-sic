---
id: M35-004
title: Drawing: selection, pen, text, style, undo
phase: M35
status: doing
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

- [ ] Every action reachable by keyboard and by pointer.
- [ ] View-model tests under `#[gpui_kit::test]`.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
