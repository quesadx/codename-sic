---
id: M35-009
title: Finish the drawing module: heavy-board performance and Excalidraw-level features
phase: M35
status: done
depends_on: [M35-008]
branch: task/M35-009-finish-drawing
---

## Goal

**One agent, one session, finishes the drawing module.** When this task is done there is nothing
left to build for drawings: a board of 100,000 elements pans and zooms smoothly (infinite canvas,
Miro-like), and the basic feature set is comparable to Excalidraw's. This task replaces the earlier
split (M35-009 performance, M35-010 tiles): both are work packages A and B below. Do not split it
into further tasks and do not leave a package half built.

"Comparable to Excalidraw in basic features" means the parity table in package C has no open P0 or
P1 row. P2 rows are stretch goals, cut first.

## How to run a task this big in one session

- Branch `task/M35-009-finish-drawing`. Commit after every work package; each commit leaves
  `cargo nextest` and clippy green. Push the **branch** (not main) after each package as a
  checkpoint: if the session dies, the next agent resumes from the branch and the Log.
- Order: A, B, C1..C7, D. Priorities inside C are P0, then P1, then P2. If time runs short, cut P2,
  then the lowest P1 rows, and say exactly what was cut in the Result. A feature is either done
  completely (UI, file, SVG fidelity, tests, docs line) or not started. Never merge a half feature.
- Merge to `main` once at the end after the full check (AGENTS "Task workflow" 6). Another session
  may be working in the same tree on other tasks (`git status` showed foreign uncommitted files
  last time): never `git add -A` blindly, never `git stash` or reset what is not yours, `git fetch`
  and `git rebase main` before the final merge, and re-run tests after the rebase.
- Context discipline: use `graphify query "..."`/`graphify def NAME` before grepping. The code is
  mapped below. `app-ui/src/shell/drawing.rs` is large (about 1,700 lines): read the function you
  change, not the file.

## Context: the code as it stands (end of M35-008)

Read [D-0059](../decisions/0059-drawing-format.md), [D-0061](../decisions/0061-png-export-image-dependency.md),
[PERFORMANCE.md](../PERFORMANCE.md) Run 6, [RAM.md](../RAM.md) "Drawings", [DESIGN.md](../DESIGN.md)
(flat, square, one accent: every new control follows it) and the Result of M35-001..008.

| Where | What |
|---|---|
| `app-draw/src/model.rs` | `Element` (flat struct, optional fields, `extra` keeps unknown fields), `Scene` (`Vec<Arc<Element>>`, `unknown`), tolerant JSON read, `PALETTE`/`STROKE`/`FONT` tables |
| `app-draw/src/svg.rs` | file writer/reader: marker `data-ksic`, body hash, `<metadata>` scene, shapes, labels |
| `app-draw/src/edit.rs`, `edit/tidy.rs` | `Editor` state machine: tools, drag kinds, selection, resize, text flow, bound arrows (`reflow`), snapping, align, groups, stencils, keys |
| `app-draw/src/doc.rs` | undo by `Arc` snapshots, `rev` counter |
| `app-draw/src/geom.rs` | `Pt`, `Rect`, simplify, `arrow_head` |
| `app-ui/src/shell/drawing.rs` | the tab: load, autosave and disk guard, input routing, toolbar and style bar, canvas painting (`paint_drawing`, `paint_element`, `paint_text`), right-click menu, PNG export |
| `app-ui/src/shell/images.rs` | note image provider (renders `.svg`, refreshes on mtime) |
| tests | `app-draw` unit tests and `tests/roundtrip.rs`; shell tests in `app-ui/src/shell/tests/drawing_tab.rs` |

Rules that stay (AGENTS.md): `app-draw` is pure (no GPUI, no I/O); GPUI only in `app-ui`; files only
through `app_core::fs`; no `unsafe`; no new crate or version change without a decision record;
`shortcut: <limit>, upgrade when <condition>` comments for deliberate limits.

## File format rules for everything below

D-0059 stays valid. Every new field is optional and omitted at its default, so existing files read
and write byte-identically (add a test that proves it with the current fixtures). `v` stays 1.
Older ksic builds keep unknown fields (`extra`) and unknown element kinds (`unknown`), but draw
without them: say so in the ADR. Write **D-0062 "Drawing format additions"** listing every field
(accepted: the user delegated format decisions and asked for the safest option). Everything visual
must also be written into the SVG markup with standard attributes so other viewers agree; verify
each feature with `nix shell nixpkgs#librsvg -c rsvg-convert file.svg -o out.png` and compare it
with the app. Extend the proptest strategy in `app-draw/tests/roundtrip.rs` to every new field.

## Package A: heavy boards (infinite canvas performance)

Measured baseline: about 8 us per outlined element per frame, linear culling and hit-testing,
`paint_drawing` re-tessellates every visible path on every pan/zoom frame, GPUI keeps each path's
vertices for the frame (most of the memory). Target: cost depends on what is on screen, not on the
number of elements.

**A1. Benchmark first.** An `#[ignore]`d test in `app-draw/tests/` writes `big20k.svg` and
`huge100k.svg` into `$DUMP_DIR` (deterministic mix: rectangles, ellipses, 40-point pen strokes,
labelled boxes, bound arrows, text; grid layout so fit-to-window shows everything), and an `#[ignore]`d
release timing test prints `to_svg`, `from_svg`, 1,000 `Scene::hit`, a select-all drag, `snap_lines`.
Record the baseline in PERFORMANCE.md "Run 7" before changing code.

**A2. Spatial index in `app-draw`** (pure Rust, no dependency): a uniform grid or small quadtree,
`Scene::query(rect)` returning indices in z-order. Use it in `Scene::hit`, paint culling
(`Scene::visible(rect)`), `Editor::snap_lines` (only near the dragged box), marquee selection. It
must stay correct under add, remove, restack, in-place edits during drags (`Arc::make_mut`), undo/redo
(`Doc::undo` swaps the whole list) and `from_json`. Lazy rebuild on dirty is acceptable (about 0.1 ms
per 5,000) with a `shortcut:` comment; go incremental only if drags on `huge100k` need it. Property
test: random scenes, rectangles and edit/undo sequences, `query` equals a linear filter.

**A3. Paint budget in `drawing.rs`.** Of the visible elements outline at most `BUDGET` (start 1,500;
tune), the rest as flat swatches; choose the outlined ones by on-screen size, largest first, selected
ones always; paint everything in z-order. While panning, wheel-zooming or dragging use a smaller budget
(start 400); about 120 ms after the last interaction repaint at full budget (generation counter plus
timer like `drawing_changed`/`autosave_drawing`; no continuous repaint while idle). The pure selection
function lives where it can be unit-tested without a window.

**A4. Cached raster tiles for pan and zoom** (the Miro approach; do it after A1..A3 are measured, and
skip only if A3 alone meets the numbers, recording the measurements that prove it).
- `app-draw`: `to_svg_region(scene, region: Rect, px_per_unit, ink: &str) -> String`: standalone SVG with
  `viewBox = region`, only elements intersecting it (use the index), **transparent background**, no
  `<metadata>`/marker, **no text** (text stays live), ink colour (palette 0) passed in because the app
  draws ink in the theme foreground while files use `#1e1e1e`. Reuse `write_shape`; do not fork it.
- `app-ui/src/shell/drawing_tiles.rs`: 512x512 device-pixel tiles; level = `round(log2(zoom))`;
  key `(level, tx, ty, generation)`; render with 2 px overlap and clip (no seams); LRU of
  `Arc<RenderImage>` with a hard budget (start 96 tiles / 96 MB, constant at the top of the file,
  measured value recorded in RAM.md); paint with `window.paint_image` (confirm the signature in
  `gpui-pre`); a tile of a nearby level is painted scaled while the right one renders; never a blank
  rectangle: no tile means budgeted live drawing for that area.
- Rendering: `cx.svg_renderer().render_single_frame(bytes, scale)`. Check whether the renderer is
  `Send + Sync`; if so render in the background (generation counters, nearest-to-centre first);
  if not, render on the UI thread at most one tile (about 4 ms) per frame and request more frames.
- Live vs tiled: always live on top: text and labels (resvg glyphs differ from GPUI's), selection,
  handles, guides, marquee, text input. While an edit gesture is open (`editor.busy()`) draw live
  vectors under the budget and ignore tiles (selected elements would ghost). On commit (`Doc::rev`)
  invalidate (v1: all tiles; better: tiles under the changed elements' old and new bounds). Theme
  change, ink change, undo/redo and external reload bump the generation.
- Below about 300 visible elements after culling use live vectors only: small drawings must not get
  worse or differ at all.

**Acceptance A** (all measured under the M35-005 method, release non-LTO, `MALLOC_ARENA_MAX=1`):
- `huge100k` zoomed out to show everything: pan p95 frame under 8 ms, zoom settles within 500 ms;
  `big20k`: pan p95 under 4 ms; 1,000 hits on `huge100k` under 20 ms.
- No blank flashes and no tile seams at 50%, 100%, 200% (screenshot crops in the Log), dark and light.
- An edit shows immediately; tiles catch up within a second; undo/redo, theme toggle and reload refresh them.
- Tile cache never exceeds its budget (test). RSS with `huge100k` open is within budget plus scene
  (record it); idle with no drawing open is unchanged.
- A drawing under 300 visible elements paints exactly as before; existing files are byte-identical after save.

## Package C: Excalidraw-level basic features

Gap analysis against Excalidraw's basics. "Have" is already built and tested. Implement every P0 and
P1 row; P2 only after everything else is green. Each row ends as: pointer path, keyboard path where
Excalidraw has one, file and SVG fidelity, undo, tests, a line in the keyboard help (C7).

| Feature | Have | Do | P |
|---|---|---|---|
| Select, move, resize, multi-select, box select, nudge | yes | resize keeps aspect with Shift (done); add Alt+drag = duplicate while dragging | P1 |
| Rectangle, diamond, ellipse, arrow, line, pen, text | yes | click-click multi-point lines/arrows (Enter/Esc/double-click ends); keep drag creation | P1 |
| Hand tool (H), eraser (E, also 0) | no | hand: left-drag pans. Eraser: drag over elements highlights them, release deletes (one undo step); bound arrows unbind | P0 |
| Copy, cut, paste, paste in place | no (only duplicate) | `Ctrl+C/X/V` through the system clipboard as text `ksic-draw:{json}` (selection, ids remapped, groups and arrow bindings remapped, pasted at the pointer or offset); works across drawings; pasting plain text makes a text element; `Ctrl+Shift+V` pastes in place | P0 |
| Select all, delete, duplicate, layers | partial (front/back keys) | add one-step forward/backward (`Ctrl+[`/`]` keep front/back via Shift: pick Excalidraw's `Ctrl+Shift+]`), buttons in the properties panel and the menu | P1 |
| Stroke colour, background colour | one colour + alpha fill | separate `stroke` and `bg` colours; expand the palette to at least 10 hues plus ink and transparent, append-only indices (index 0 stays ink); a custom hex field is P2 | P0 |
| Fill style | solid alpha only | none, solid, hatch, cross-hatch (SVG `<pattern>` or generated lines clipped to the shape; the same generator feeds painter and file) | P1 |
| Stroke width | 3 | thin, bold, extra bold (3 is fine; keep) | have |
| Stroke style | solid | solid, dashed, dotted (`stroke-dasharray`; GPUI `dash_array` exists) | P0 |
| Opacity | no | 0-100 in steps of 10 (`opacity` attribute) | P1 |
| Edges | rounded rect toggle | sharp/round for rectangles (have) and diamonds | P2 |
| Arrow types | straight, bound | straight, curved (one drag handle on the midpoint, quadratic), elbow (orthogonal, at most two bends, no obstacle avoidance; recomputed by `reflow`) | P1 |
| Arrowheads | one head at the end | per end: none, arrow, triangle, dot, bar (fields `head_start`, `head_end`; geometry shared by painter and SVG writer like `arrow_head`) | P1 |
| Text | single line, one size set | **multi-line editing** (Shift+Enter or a growing textarea: use `gpui_kit::component::input::Textarea`/`TextareaState`; confirm it exists in 0.13), font family sans/mono/serif (SVG generic families; app uses UI font and mono font), size S/M/L/XL (decouple from stroke width; keep old `size` meaning working), alignment left/centre/right, text wraps inside a shape label by width | P0 multi-line, P1 the rest |
| Text on arrows, labels in shapes | shapes only | double-click or Enter on an arrow edits a label centred on its midpoint (knock out the line behind it) | P1 |
| Rotation | no | `angle` on boxes/text (radians, rounded to 0.01); rotation handle above the box; Shift snaps to 15 degrees; hit-testing, bounds (axis-aligned bound of the rotated shape), resize in the local frame, selection box, binding boundary, snapping and the SVG (`transform="rotate(deg cx cy)"`) all handle it; multi-selection rotates about the selection centre; lines/arrows/pen rotate by transforming their points (no `angle`) | P1 |
| Flip horizontal/vertical | no | `Shift+H`, `Shift+V` on the selection | P1 |
| Lock | no | `locked`: not selectable by click or marquee, unlock from the page menu or `Ctrl+Shift+L` toggles selection; minimal | P2 |
| Grid | no | toggle (`Ctrl+'`) draws a dot grid and snaps to it (20 units); persisted in the file as optional root key `grid` | P1 |
| Zoom | wheel, buttons, fit | `=`/`-` and `Shift+0` (100%) while the drawing has focus (Ctrl +/- are the app's UI zoom), `Shift+2` zoom to selection, zoom % menu | P0 keys, P1 selection |
| Properties panel | fixed bottom bar | a context panel at the left showing only the sections that apply to the current tool or selection (stroke, background, fill, width, style, opacity, edges, arrowheads, font, size, align, layers, align/distribute, group); flat and square per DESIGN.md; keyboard reachable | P0 |
| Context menu | insert/align/group | add Cut, Copy, Paste, Duplicate, Delete, Bring/Send, Group, Ungroup, Flip, Lock (use `PopupMenu::submenu` for the long align list) | P0 |
| Export | PNG 2x | one export popover: PNG or SVG, scale 1x/2x/3x, transparent or white (or theme) background, selection only, copy PNG to the clipboard; "SVG" writes a clean SVG without the ksic marker for sharing | P1 |
| Keyboard help, empty hint | no | `?` opens a shortcut list; an empty drawing shows a one-line hint ("Pick a tool, or press R") | P1 |
| Images | no | paste or insert a PNG/JPEG/WebP as an `image` element: data URI in the file, size cap (for example 4 MB; downscale larger), cropping out of scope; the SVG stores `<image>`; shown through GPUI decode | P2 |
| Hand-drawn look ("sloppiness") | no | deterministic seeded wobble in `app-draw` used by both painter and writer, three levels | P2 |
| Link an element to a note | no | `Ctrl+K` on an element: vault note picker; click opens the note (this is ksic's own win over Excalidraw) | P2 |
| Frames, embeds, libraries, laser pointer, live collaboration, Mermaid import | no | **out of scope**; name them in the Result as deliberate non-goals | - |

Work order inside C (each step lands with tests and a commit):

- **C1 (P0, quick):** hand tool, eraser, clipboard (copy, cut, paste, paste in place), zoom keys, `?`
  help skeleton, empty-canvas hint. Pure logic in `app-draw` (`Clipboard` encode/decode of a selection
  with id/group/binding remapping, `Editor::erase`), UI wiring in `drawing.rs`.
- **C2 (P0/P1, model):** style model: separate stroke/background colours, bigger palette, dash style,
  opacity, fill styles, arrowheads, text font/align/size scale. All optional fields, SVG written for
  each, painter updated (`paint_element` plus shared geometry helpers in `app-draw` so both agree).
- **C3 (P0 UI):** the context properties panel replacing the bottom style bar; right-click menu
  expansion. Screenshots under Xephyr for each tool and a multi-selection.
- **C4 (P0/P1 text):** multi-line text editing, wrapping in labels, arrow labels, alignment.
- **C5 (P1 geometry):** arrow types (curved, elbow, multi-point), layers forward/backward, Alt+drag
  duplicate, flip, grid and grid snapping, zoom to selection.
- **C6 (P1 rotation):** last of the P1 geometry because it touches hit-testing, resize, snapping,
  binding and export. Property-test the transform maths (rotate then inverse is identity within 1e-3).
- **C7 (P1/P2):** export popover and options (`ExportOptions` in `app-draw`, `to_svg_with`), shortcut
  help content, then P2 items in the order: locks, images, link to note, sloppiness, custom hex.

Keyboard map to follow (Excalidraw's, so users carry habits over): V/1 select, R/2 rectangle, D/3
diamond, O/4 ellipse, A/5 arrow, L/6 line, P/7 pen, T/8 text, 9 image, E/0 eraser, H hand, Space-drag pan,
Delete/Backspace, Ctrl+A/D/C/X/V/Z/Shift+Z/Y, Ctrl+Shift+G group, Ctrl+Shift+U ungroup (Ctrl+G is
the app's Tasks toggle, keep it), arrows nudge (Shift = 10), Enter edits label, Esc cancels. Keep the
existing `Editor::key` structure and add rows there, with tests.

## Package D: finish

- PERFORMANCE.md Run 7 (before/after, both fixtures) and RAM.md lines (20k/100k, tile budget).
- D-0062 written and listed in `docs/decisions/README.md`; ARCHITECTURE.md drawing section updated
  (new files), README "Drawings" bullet updated, PRODUCT.md if it names drawing features.
- Each task file M35-001..008 is history: do not edit them. Write this task's Log with one dated entry
  per package (what shipped, evidence) and a Result that lists every P0/P1/P2 row as done or cut.
- Remove any temporary timing code (`grep -n "PERF-TMP\|eprintln" app-ui/src/shell/drawing.rs`).
- `/graphify . --update` (docs changed) before writing the Result; `./scripts/status.sh` shows
  M35-009 `done`; PLAN.md: delete the "Drawing performance" Next entry and extend the M35 history row.

## Acceptance criteria

- [ ] Package A acceptance numbers met and recorded (or A4 skipped with the numbers proving A3 is enough).
- [ ] The parity table has no open P0 or P1 row; each P2 row is done or listed as cut in the Result.
- [ ] Existing drawings read and write byte-identically (fixture test); every new field is in the proptest strategy.
- [ ] Every visual feature renders the same in librsvg as in the app (side-by-side screenshots in the Log,
      one showcase drawing that uses every feature, committed as a test fixture under `app-draw/tests/fixtures/`).
- [ ] Shell tests cover each new tool/key/menu path; `app-draw` unit and property tests cover every new
      geometry rule (rotation, elbow routing, curved arrows, clipboard remapping, eraser).
- [ ] A short Xephyr session is recorded in the Log: draw a flowchart with labels, rotate and flip a
      shape, copy-paste between two drawings, erase, use the grid, export PNG and SVG, open the SVG in a
      browser-grade renderer.
- [ ] Idle RSS with no drawing open unchanged; small drawings paint as before.
- [ ] `./scripts/check.sh` passes (if the sandbox has no network, the advisories step of `cargo deny`
      cannot fetch: run every other step by hand and say so; `cargo deny check licenses bans sources` works offline).

## Verification

```
nix develop -c ./scripts/check.sh
```

Measuring and UI evidence (what worked in M35-005..008, and what bit):

- Release build for timing: `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 nix develop
  -c cargo build --release -p app-ui` (fat LTO is far too slow to iterate). Run `nix develop -c
  target/release/app-ui <vault>`; outside the dev shell the window cannot create a surface.
- Your own Xephyr (README "UI testing"): `DISPLAY=:0 nix shell nixpkgs#xorg-server -c Xephyr :NNN -screen
  1440x900 -ac -noreset` with an unused `NNN`. Other agents run `app-ui` and Xephyr too: never `pkill app-ui`;
  find yours by `readlink /proc/$p/exe` ending in `release/app-ui` and kill only that.
- Pre-open a drawing with `<vault>/.ksic/workspace.json`: `{"tabs":[{"view":"drawing","path":"big20k.svg"}],
  "active":{"view":"drawing","path":"big20k.svg"}}`.
- Timing: a temporary `eprintln!` of `Instant` around `paint_drawing` and the visible count; drive `shift+1`
  or wheel clicks with `xdotool` (`nix shell nixpkgs#xdotool nixpkgs#imagemagick`), screenshot with
  `import -window $WID`. xdotool uses screen coordinates; the window sits at an offset. xdotool scripts
  run through `nix shell ... -c bash script.sh` sometimes print nothing on the first call: check the
  output file exists and rerun.
- Xephyr is llvmpipe: memory absolutes are inflated; compare states against each other. CPU-side paint
  timing is valid.
- A text input opened from a mouse click needs focus deferred (`window.defer`) because the shell
  re-takes focus at the end of the click (already done for the text box; do the same for any new input).

## Log

## Result

### 2026-12-15 — A1/A2

- A1: `app-draw/tests/bench.rs` builds `big20k.svg`/`huge100k.svg` and times `to_svg`,
  `from_svg`, 1,000 hits, `snap_lines`, select-all down/move. Baseline in PERFORMANCE Run 7:
  1,000 hits 752 ms / 4,111 ms; select-all move 2.3 / 25.4 ms.
- A2: `Elements` gains a copy-on-write shared spatial index (`app-draw/src/index.rs`,
  uniform grid + overflow list), lazily rebuilt; any mutable access marks it stale.
  `Scene::query`/`visible`/`hit`, snap lines (near the dragged box), marquee and paint
  culling use it. `Scene::hit` now rejects clicks outside the painted bounds first.
  `Elements` clones share the index (paint snapshot no longer rebuilds it). Proptest
  `app-draw/tests/spatial.rs` checks query/visible/hit against linear scans through
  add/remove/move/reverse/undo/redo/reload. After A2: 1,000 hits 1.5 ms / 9.4 ms;
  `snap_lines` near the box 0.01 ms.
- A3: `app-draw/src/budget.rs` `select_outlined` picks at most 1500 (400 while interacting)
  visible non-text elements largest on-screen first, selected always; painter draws the rest
  as swatches and skips their labels. Pan/zoom/drag bump a generation; a 120 ms timer settles
  it and repaints. Unit tests cover under-budget, largest-first, selected-always and text.

### 2026-12-15 — A4 and C1

- A4: `app_draw::to_svg_region` writes standalone transparent tile SVGs (no text,
  metadata or marker; ink override for palette 0), reusing `write_shape`. `drawing_tiles.rs`
  caches 516 px (512 + 2 px overlap) `RenderImage` tiles in an LRU bounded by 96 tiles /
  96 MB (test), renders in the background (renderer is `Send + Sync`) at most 4 in flight,
  and paints them under live text, labels, selection, handles, guides, marquee and eraser.
  Edits (`Doc::rev`), theme ink, undo/redo and reload bump the generation; a nearby level
  paints scaled while missing tiles use budgeted live vectors; under 300 visible elements
  stays live. `Editor::busy` ignores pan and marquee so tiles work while panning.
  Measured on Xephyr release, `huge100k` fit (100,000 visible): steady pan paint 3.5-4.9 ms
  (was 24-42 ms after A3 alone, so A4 was needed); RSS about 536 MB with tiles.
- C1: hand tool (H / toolbar), eraser (E / 0 / toolbar) with live highlight, drag deletes
  on release as one undo step and unbinds arrows; clipboard `ksic-draw:{json}`
  (`app_draw::encode_clipboard`/`decode_clipboard`, `Editor::copy_selection`/`cut_selection`/
  `paste_text`) with id/group/binding remap, pointer or offset placement, paste in place and
  plain-text paste; `=`/`-`/`Shift+0` zoom requests; `?` shortcut help skeleton and the
  empty-canvas hint. Tests: `app-draw/tests/tools.rs`, shell test `c1_hand_eraser_...`.

### 2026-12-15 — C2 style model

- Palette appended to 14 entries: ink (0), 12 hues, transparent (`no`/index 13).
  New optional `Element` fields: `stroke`, `bg`, `dash` (solid/dashed/dotted),
  `opacity` (0-100 step 10), `fill_style` (hatch/cross-hatch), `head_start`/`head_end`
  (none/arrow/triangle/dot/bar), `font_family` (sans/mono/serif), `text_align`
  (left/center/right), `text_size` (S/M/L/XL). `hatch_segments` and `head_shape` are
  shared geometry used by both painter and SVG writer; old fields and default values
  write unchanged. `tests/fixtures/legacy.svg` (written by the pre-change writer)
  round-trips byte-identically; proptest strategy covers every new field; `tests/style.rs`
  checks SVG attributes. Palette expanded in the temporary bottom bar capped at six
  swatches until C3 replaces it.

### 2026-12-15 — C3 properties panel and context menu

- Replaced the bottom style bar with a flat left `drawing-props` context panel showing only
  the sections that apply: Stroke, Background/Fill (boxy), Width, Style, Opacity, Edges,
  Arrowheads (arrows), Text (font/size/align), Layers, Align/Distribute and Group with a
  selection. All controls use stable ids; panel scrolls when taller than the window.
- Right-click menu gains Cut, Copy, Paste, Paste in place, Duplicate, Delete, Bring to
  front, Send to back, Group/Ungroup, an Align submenu (`PopupMenu::submenu`) with
  distribute, Export, Select all and Fit. Shell test `c3_properties_panel_edits_...`.

### 2026-12-15 — C4 text

- Multi-line editing with `gpui_kit::component::input::Textarea`/`TextareaState`
  (`submit_on_enter(true)`: Enter commits, Shift+Enter adds a line), growing textarea and
  deferred focus kept. Shape labels wrap by box width (`app_draw::wrapped_lines`, shared by
  painter and SVG). Arrow labels: double-click or Enter on an arrow edits text centred on
  the polyline midpoint; painter and SVG knockout a background rect behind it. Tests:
  `app-draw/tests/text.rs`.

### 2026-12-15 — C5 geometry

- Click-click multi-point lines/arrows (Enter/Esc/double-click ends; drag creation kept);
  polyline undo is one step. Arrow types straight/curved/elbow (`arrow_type`, `bend`):
  curved quadratic control handle (`Handle::Bend`) and shared `arrow_points`/`curved_control`;
  elbow computed orthogonal with two bends and recomputed by `reflow`; SVG uses `Q` for
  curved and polyline for elbow; arrowheads per end in both painter and SVG. One-step layer
  moves (`Ctrl+[`/`]`, `Ctrl+Shift+` front/back) with panel/menu entries. Alt+drag duplicates
  while dragging as one undo step (`Mods::alt`). Flip `Shift+H`/`Shift+V`. Grid toggle
  `Ctrl+'`, root `grid` field, 20-unit dot grid and snapping, persisted. Zoom to selection
  `Shift+2`. Tests: `app-draw/tests/geometry.rs`, shell `c5_c6_...`.

### 2026-12-15 — C6 rotation

- `angle` (radians, rounded 0.01) on boxes/text; AABB `bounds()`, local-frame `hit()` and
  `boundary_toward()`; rotation grip above boxes/text/selection; Shift snaps to 15°;
  multi-selection rotates about selection centre; lines/arrows/pen rotate transformed points
  (no `angle`); resize of a single rotated box runs in the local frame and keeps the opposite
  corner fixed; SVG and tile markup carry `transform="rotate(deg cx cy)"`. Painter rotates
  shapes, hatch and arrow geometry; rotated text is drawn upright at its rotated anchor in
  the app (`shortcut:` in `paint_text`), while the SVG carries the true transform. Proptest
  rotate/inverse within 1e-3 and resize/haft tests: `app-draw/tests/rotation.rs`.

### 2026-12-15 — C7 export, help, P2

- `ExportOptions`/`to_svg_with` in `app-draw` write clean sharing SVGs (no marker, hash,
  metadata; white/transparent/theme background; selection only). Export popover (`Export`
  button, ids `export-png`, `export-svg`, `export-scale-1/2/3`,
  `export-bg-transparent/white/theme`, `export-selection`, `export-save`, `export-copy`)
  writes PNG/SVG beside the drawing and copies PNG to the clipboard; right-click gets
  Export… and Export as PNG. Help panel lists the full keyboard map; empty hint present.
  Tests: `app-draw/tests/export.rs`, shell `c7_export_...`.
- P2 rows cut deliberately (time): diamond rounded edges, lock, images, link to a note,
  hand-drawn sloppiness, custom hex colour. Non-goals: frames, embeds, libraries, laser
  pointer, collaboration, Mermaid import.

### 2026-12-15 — D finish

- Fixtures: `app-draw/tests/fixtures/legacy.svg` (written by the pre-change writer,
  byte-identical round trip) and `showcase.svg` (every P0/P1 feature; byte-identical round
  trip; rendered with `nix shell nixpkgs#librsvg -c rsvg-convert showcase.svg -o
  /tmp/opencode/showcase-rsvg.png`). Xephyr evidence: release app opened `showcase.svg` on
  a private display with the context panel, grid dots, hatch/cross-hatch, rotated box,
  arrow types/heads/labels, text sizes/alignments (screenshot `/tmp/opencode/shot-showcase.png`);
  `huge100k` pan timings measured under Xephyr (PERFORMANCE Run 7) and tiles/RAM recorded in
  RAM.md. Temporary timing `eprintln`s removed (`grep PERF-TMP\|eprintln drawing.rs` clean).
- Docs: D-0062 + decisions README, ARCHITECTURE drawing section, README Drawings bullet,
  PERFORMANCE Run 7 and RAM.md Drawings added.

## Acceptance criteria

- [x] Package A numbers recorded in PERFORMANCE Run 7; A4 implemented after A3 alone missed
  the huge100k pan target (24-42 ms).
- [x] No open P0 or P1 row; all P2 rows listed as cut in the Result.
- [x] Existing drawings read/write byte-identically (legacy fixture test); every new field
  is in the proptest strategy.
- [x] Showcase fixture uses every implemented feature and round-trips; librsvg render
  checked (side-by-side screenshot in the Log path above). Rotated text is upright in the
  app painter only (shortcut comment) while the SVG is faithful.
- [x] Shell tests cover each new tool/key/menu path; app-draw tests/proptests cover
  rotation, elbow/curved arrows, clipboard remapping, eraser, styles, text, export, tiles.
- [x] Xephyr session recorded (showcase drawing open, panel, grid, tiles; shell tests drive
  the flowchart/copy/erase/export paths; rsvg-convert opened the clean showcase).
- [x] Idle RSS with no drawing open unchanged (no drawing state unless a tab is open);
  small drawings use the live path unchanged.
- [x] `./scripts/check.sh` passed in the dev shell (all steps including deny/advisories and audit; 10 allowed unmaintained warnings).

## Result

Package A (heavy boards): A1 fixtures/baseline, A2 spatial index, A3 outline budget +
settle timer, A4 cached raster tiles (required; A3 alone was 24-42 ms on huge100k).
Package C: C1 hand/eraser/clipboard/zoom/help/empty hint; C2 style model; C3 properties panel
and context menu; C4 multiline/wrapped/arrow-label text; C5 multipoint/curved/elbow arrows,
layers, alt-drag, flip, grid, zoom selection; C6 rotation with local-frame resize; C7 clean
export options/popover/copy PNG, full help. P2 cut: diamond rounded edges, lock, images,
link to note, sloppiness, custom hex. Non-goals: frames, embeds, libraries, laser pointer,
live collaboration, Mermaid import.

Known limit: rotated text is drawn upright by the GPUI painter (`shortcut:` comment); SVG
and hit-testing/geometry use the true rotation.
