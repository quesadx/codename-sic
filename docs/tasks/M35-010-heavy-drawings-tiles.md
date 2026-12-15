---
id: M35-010
title: Heavy drawings: cached raster tiles for pan and zoom
phase: M35
status: todo
depends_on: [M35-009]
branch: ""
---

## Goal

Panning and zooming a drawing no longer re-draws its elements. The page is shown from cached
picture tiles (like map tiles) rendered in the background; a pan moves finished pictures, a zoom swaps
tile levels. Cost per frame depends on the number of tiles on screen, not on the number of elements,
so a Miro-sized board stays smooth. Editing still draws live vectors.

## Context

- Builds on [M35-009](M35-009-heavy-drawings-budget.md): its benchmark fixtures, spatial index and
  paint budget. Read its Result first and keep its budget as the fallback for any area without a tile.
- GPUI already rasterises SVG for the app: `cx.svg_renderer().render_single_frame(svg_bytes, scale)`
  returns an `Arc<RenderImage>` (BGRA, drawn at 2x). It draws the math in notes and drawings in notes
  ([D-0060](../decisions/0060-math-rendering.md), M35-008). `app-draw` already writes SVG
  (`app-draw/src/svg.rs`). No new dependency is needed.
- Constraints: `app-draw` stays pure (no GPUI). GPUI types only in `app-ui`. File access through
  `app_core::fs`. No `unsafe`. No new crate without a decision record.

## Design (follow it, or write down why you changed it)

1. **Tile SVG from `app-draw`.** Add `to_svg_region(scene, region: Rect, px_per_unit: f32,
   ink: &str) -> String`: a standalone SVG whose `viewBox` is `region`, sized in pixels, that contains
   only the elements intersecting `region` (use the M35-009 index), **transparent background** (no page
   rect), no `<metadata>`, no `data-ksic`, and **no text elements** (text stays live, see 4). The ink
   colour (palette index 0) is passed in, because in the app ink follows the theme foreground while
   files use `#1e1e1e`; every other colour stays fixed. Reuse the existing `write_shape` code; do not
   fork it. Unit-test that a region SVG parses as XML and that the file writer's output is unchanged.
2. **Tile grid in `app-ui`** (new module `app-ui/src/shell/drawing_tiles.rs`):
   - A tile is 512x512 device pixels. The zoom level is `round(log2(view.zoom))`, clamped, so a tile
     at level `l` covers `512 / 2^l` scene units. Key = `(level, tx, ty)` plus a generation.
   - Render a tile with 2 px of overlap on every side and clip, so anti-aliased edges do not show
     seams. Cache `Arc<RenderImage>` per key in an LRU with a hard budget (start at 96 MB or 96 tiles;
     put the constant at the top of the file and record the measured value in RAM.md).
   - Paint with `window.paint_image(bounds, corner_radii, image, frame_index, grayscale)` (confirm the
     exact signature in `gpui-pre`), positioned from the view transform. A tile of a nearby level is
     painted scaled while the right one renders (no blank flashes).
3. **Background rendering.** Rasterise off the UI thread if `SvgRenderer` is `Send + Sync` (check;
   `cx.svg_renderer()` returns a cloneable handle, `images.rs` captures one in a closure). If it is not
   thread-safe, render on the UI thread with a per-frame budget (at most one tile, about 4 ms) and
   request another frame until the visible tiles are done. Use `spawn_guarded`-style generation counters
   so a stale tile (older scene or theme generation) is dropped. Prioritise tiles nearest the view centre.
4. **What is a tile and what is live.**
   - Tiles: all rectangles, ellipses, diamonds, lines, arrows and pen strokes.
   - Always live, painted over the tiles: text and shape labels (GPUI shapes and caches text; resvg
     would use different glyphs and the picture would change when tiles swap in), the selection box,
     handles, guides, marquee, the text input, the toolbar.
   - **Editing gesture in progress** (`editor.busy()`: drag, resize, pen, text box): paint everything as
     live vectors under the M35-009 budget and ignore the tiles; selected elements would otherwise show
     a stale ghost in the tile. When the gesture commits (`Doc::rev` changes), mark the affected tiles
     dirty (v1 may invalidate every tile; better: tiles intersecting the changed elements' old and new
     bounds, which needs a list of changed ids from `Doc`; add one only if v1 is too slow on edit) and
     keep drawing live until the tiles are re-rendered.
   - Theme change (light/dark) and ink colour change bump a generation: tiles drop.
5. **When not to tile.** Below a threshold (say 300 visible elements after culling) keep live vectors:
   they are exact and cheap, and the tile path must not make small drawings worse.
6. **Zoom.** Wheel zoom changes the level in steps; while a zoom gesture is active paint the scaled
   nearest-level tiles; once settled for about 120 ms request the exact level (same debounce as M35-009).
7. **Fit, resize, and fast pans** must never block: if no tile exists for an area, fall back to the
   budgeted live drawing for that area, never to a blank rectangle.

## Scope

In:

- `to_svg_region` in `app-draw` with tests; the tile cache, scheduler and painter in `app-ui`.
- Integration into `drawing_content` / `paint_drawing` as described; invalidation on commit, on
  undo/redo, on theme change and on reload from disk.
- Memory budget with eviction; a test that eviction keeps the cache under budget.
- Benchmarks against the M35-009 fixtures, recorded in PERFORMANCE.md (Run 8) and RAM.md.
- ADR only if you add a dependency, change the file format or change the vendored GPUI/wgpu code
  (none of these should be necessary). If something forces one, stop and ask the user.

Out:

- Live collaboration, streaming a board from the network, GPU-instanced geometry (vendored wgpu work).
- Changing the file format or dropping the duplicated markup (a separate decision, see Follow-ups).
- Tiling the garden or any other view.

## Acceptance criteria

- [ ] On `huge100k` (M35-009) zoomed out to show everything, pan p95 frame time is under 8 ms and zoom
      steps settle within 500 ms; on `big20k` the same under 4 ms for pans.
- [ ] No blank flashes: a screenshot sequence during a fast pan and a zoom (xdotool) shows no empty
      areas where drawing exists (tiles of the wrong level are scaled, or live vectors fill in).
- [ ] No seams between tiles at 100%, 200% and 50% (screenshot, zoomed crops in the log).
- [ ] An edit is visible immediately (live vectors) and the tiles catch up within a second; undo/redo,
      theme toggle and external reload refresh the tiles.
- [ ] Tile cache never exceeds its budget (test), and total RSS with `huge100k` open stays within the
      budget plus the scene (record the number).
- [ ] A drawing under 300 visible elements paints exactly as before (no tiles).
- [ ] The file format and `to_svg` output are byte-identical to before for existing drawings.
- [ ] `./scripts/check.sh` passes.

## Verification

Same recipe as [M35-009](M35-009-heavy-drawings-budget.md#verification), plus:

- A `#[gpui_kit::test]` that opens a generated 5,000-element drawing, renders a frame, and asserts the
  tile scheduler requested tiles for the visible area and nothing outside it.
- Visual check under Xephyr at three zoom levels with a crop of a tile seam, and a dark and a light
  theme (View menu, "Toggle dark theme").
- Release build timing with a temporary `eprintln!`, removed before committing.

## Log

## Result

## Follow-ups to consider (not part of this task)

- Per-element dirty rectangles from `Doc` so an edit re-renders only the tiles it touches.
- Dropping the duplicated markup from very large files (stores the scene twice today: about 2.4 MB per
  5,000 elements); needs a format decision, because other viewers rely on the markup.
- Streaming load for files beyond about 100,000 elements.
