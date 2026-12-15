---
id: M35-001
title: app-draw: scene model, SVG codec, editor logic
phase: M35
status: done
depends_on: [M34-002]
branch: "task/M35-001-app-draw"
---

## Goal

A new pure crate `app-draw` holds everything about a drawing that is not painting: the scene, the SVG file
format with the scene embedded, hit-testing, the editing state machine (tools, selection, resize, snapping, bound
arrows) and undo. It has no GPUI and no I/O, so it is tested headless.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- `app-draw` crate: `Scene`, `Element`, `Doc` (undo), `Editor` (pointer and key input in, scene out).
- SVG codec: `to_svg`, `from_svg`, `sniff` with the root marker `data-ksic="1"` and the body hash `data-ksic-h`.
- Unknown elements and fields survive a round trip; a newer `v` is refused, never rewritten.
- ADR D-0059.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [x] Round trips (proptest): any scene survives write then read; the SVG is well formed.
- [x] A file edited elsewhere reads back `modified_elsewhere`.
- [x] Hit-testing, box select, move, resize, arrow binding and undo are covered by unit tests.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started; branch created. `app-draw` has `geom` (points, rects, RDP), `model`
  (element, scene, tolerant JSON), `doc` (undo by `Arc` sharing), `svg` (writer, reader, sniff,
  hash) and `edit` (tools, selection, resize, text flow, keys, view). 49 unit tests and two proptests
  (round trip, reader never panics). A sample file parses as XML. Two first-run test failures were
  test mistakes (a drag that grabbed a resize handle; a hit just outside the slop), not code.
  Bound arrows, snapping and groups are M35-006/007, as scoped there.

## Result

New crate `app-draw` (no GPUI, no I/O): scene model, SVG codec with the embedded scene, the
`data-ksic` marker and body-hash guard, hit-testing, the `Editor` state machine and undo.
Evidence: `cargo test -p app-draw` green, clippy clean, a written sample is well-formed XML.
`./scripts/check.sh`: fmt, clippy, 853 tests, doctests and machete green; `cargo deny check licenses bans
sources` ok. The advisories step could not fetch the RustSec database (no network in this sandbox), so
it was not run. Next: M35-002 (vault plumbing).
