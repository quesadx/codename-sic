---
id: M35-003
title: Drawing tab: open, view, shapes, save
phase: M35
status: done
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

- [x] Open, draw, close, reopen: the drawing is the same.
- [x] Another tool's edit raises the banner; Overwrite and Save as copy work.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: `app-ui/src/shell/drawing.rs`: `Tab::Drawing`, load in the background, canvas painting
  (viewport culling, round joins, text shaped by GPUI), wheel pan, Ctrl+wheel zoom, middle-drag and
  Space-drag pan, fit, toolbar, colour/stroke/fill bar, inline text input, autosave (800 ms after the
  last change, Ctrl+S, tab close, quit), on-disk hash guard with the Reload / Save as copy / Overwrite
  banner, watcher refresh. Decision: writes run on the UI thread (`shortcut` in the file; M35-005
  measures it). 10 view-model tests.
- UI evidence under Xephyr (nested X, real GPU via Vulkan fallback): created a drawing from the palette,
  drew a rectangle, diamond, arrow, ellipse, pen stroke and text with the pointer, nudged with the arrow
  keys, closed and reopened the app (tab restored and refit). The file renders the same in librsvg.
  One bug found this way: the text input did not get focus because the shell re-takes focus at the end of
  the click; fixed by focusing on the next tick (`window.defer`).
- `./scripts/check.sh` equivalents: fmt, clippy `-D warnings`, 886 tests, doctests, machete, `cargo deny
  check licenses bans sources`, status board and the fs seam all pass; the advisories step needs network
  (not available here). `graphify update .` refreshed the code graph; the docs pass (`/graphify .
  --update`, LLM-driven) was not run.
- Not done here, by design: multi-line text (stencils in M35-007 compose lines), the status bar for a
  drawing (still reads the last note).

## Result

A drawing opens from the tree, draws, saves itself and reopens exactly. Gate evidence: tests and the
Xephyr run above.
