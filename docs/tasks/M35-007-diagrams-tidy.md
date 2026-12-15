---
id: M35-007
title: Diagrams: snapping, alignment, groups, stencils
phase: M35
status: done
depends_on: [M35-006]
branch: "task/M35-007-diagrams-tidy"
---

## Goal

Make diagrams tidy: snap to other elements and a grid, align and distribute, group, and a small stencil menu
(flowchart start/step/decision, UML class box and actor) built from the existing elements.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- Snapping to other elements' edges and centres with guide lines (Ctrl turns it off); align and
  distribute commands. No grid: a grid that is not drawn is a surprise, and edge snapping covers tidiness.
- Groups (a `group` id on elements) that select, move and delete together.
- Stencils from the page's right-click menu (start, step, decision, class box, actor); no new element kinds.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [x] The file format does not change except for optional fields.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: `app-draw/src/edit/tidy.rs`. Snapping: while moving, resizing, dragging a line end or
  creating a shape, the dragged box's left/centre/right and top/middle/bottom lines snap to the same lines of
  any other element within 6 screen pixels; `Editor::guides` carries the lines to paint. Align (six
  ways) and distribute (two ways, three or more) treat a group as one unit and skip arrows, which follow
  their shapes. Groups: optional `group` id on elements (one level); clicking, dragging, marquee, delete and
  duplicate act on whole groups, a copy is a group of its own; Ctrl+Shift+G groups, Ctrl+Shift+U ungroups
  (Ctrl+G is the Tasks toggle). Stencils are plain elements in a group: Start (rounded box), Step, Decision
  (diamond), Class (box, two dividers, three text lines), Actor (head, body, arms, legs, label), one undo
  step each. UI: the page's right-click menu inserts stencils at the click and, with a selection, aligns,
  distributes and groups.
- Tests: 10 in `app-draw` (snap, Ctrl off, resize snap, align, distribute, group select/move/delete/copy,
  marquee, every stencil, stencil plus arrow) and one shell test through the real right-click menu.
  Xephyr: stencils from the menu, and a mid-drag screenshot showing the guide with the box snapped.
- Left out on purpose: a drawn grid and grid snapping; nested groups; editing inside a group without
  ungrouping (double-click still edits a text or label).

## Result

Diagrams can be laid out tidily and assembled from stencils. The file format gained only the optional
`group` field. Next: M35-008.
