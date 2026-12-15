---
id: M35-011
title: Drawing page polish: snapped panel and chrome
phase: M35
status: done
depends_on: [M35-010]
branch: task/M35-011-drawing-chrome-snap
---

## Goal

The drawing page stops looking like floating boxes over the canvas. The properties
inspector snaps flush to the left edge at the vertical middle, the toolbar and zoom/export
controls become flush bars of their respective pane (with full-height hairline sections),
and the hidden show-panel button becomes the same snapped 32px cell at the same middle-left
edge.

## Scope

In:

- Snap the drawing properties inspector to the left edge of the drawing surface, vertically
  centered, flat sidebar fill with one right hairline, content height capped to the canvas.
- Dock the drawing toolbar as a 32px content-fill bar under the tab strip with tools and
  history as hairline-separated sections.
- Move the bottom zoom bar into a flush 32px sidebar-fill bar of the drawing pane, with
  zoom, Fit and Export as full-height sections divided by hairlines.
- Restyle the hidden show-properties button as a snapped 32px cell at the same middle-left
  edge, matching the panel header toggle and fill.
- Update drawing tests and DESIGN.md.

Out:

- New drawing features, tools or `app-draw` changes.
- Changes to export popover/help overlays or motion timing.

## Acceptance criteria

- [x] The inspector is flush left, vertically centered, capped to the canvas and scrolls.
- [x] The toolbar and bottom zoom/Export bar span the drawing pane with full-height section
      dividers; no persistent floating container remains.
- [x] The hidden show button is a snapped middle-left cell matching the panel.
- [x] Tests cover the snapped panel position, hidden button anchor, and flush bars.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib shell::tests::drawing_tab
nix develop -c ./scripts/check.sh
```

UI evidence under Xephyr :150, 1440x900, showcase drawing: `/tmp/opencode/m35p-default.png`,
`m35p-selected.png`, `m35p-hidden4.png`.

## Log

- 2026-12-15 implemented snapped left-middle inspector (sidebar fill, right hairline),
  content-fill toolbar bar, sidebar-fill bottom zoom bar with three full-height sections,
  and a snapped middle-left show button cell. Updated motion/position assertions and added
  a bar alignment test. Xephyr run showed the flush edges and centered panel; panel and bars
  fit at the drawing's scale.
- 2026-12-15 `nix develop -c ./scripts/check.sh` green.

## Result

Drawing chrome is snapped to the pane: the properties inspector sits at the middle left
edge, the toolbar and bottom zoom/export bar are flush sectioned bars, and the show button
is a matching snapped cell. No app-draw or dependency changes.
