---
id: M35-003
title: Drawing tab: open, view, shapes, save
phase: M35
status: doing
depends_on: [M35-002]
branch: "task/M35-002-drawings-in-the-vault"
---

## Goal

`Tab::Drawing` opens a drawing from the tree, paints it on a GPUI canvas with pan and zoom, draws rectangles,
ellipses, lines and arrows, and saves it. Saving is automatic (debounced, flushed on close and quit) and checks the
file on disk first, like notes.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- `Tab::Drawing`, workspace persistence, title and strip entry.
- Canvas painting with viewport culling, wheel zoom, space or middle-drag pan, fit to content.
- Toolbar and one-key tool shortcuts; autosave with hash guard; the "edited elsewhere" banner.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [ ] Open, draw, close, reopen: the drawing is the same.
- [ ] Another tool's edit raises the banner; Overwrite and Save as copy work.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
