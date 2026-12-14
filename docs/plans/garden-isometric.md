# Plan: isometric (2.5D) Garden

Status: implemented 2026-12-13 as M25-001 (slices collapsed; see the task file).
Uncommitted on a dirty tree; screenshot gate passed (12/100 notes, light + dark).
Visual-only rework of the Garden tab (M14-001). No stack, product or data
change, so no ADR: `docs/DESIGN.md` is updated in the implementation task.
Anything beyond this plan (sprites, animation, free placement) would break
DESIGN rules and would need its own ADR.

## The cut (ponytail)

No game engine, no sprite/image assets, no new dependency, no rotation,
zoom, pan, drag or animation. Isometric is a projection applied to the grid
the Garden already has: the model, encodings and interactions stay exactly
as they are, only `Layout::compute`, `paint`, keyboard stepping and hit
testing in `app-ui/src/shell/garden.rs` change. If the result looks worse,
reverting is cheap because nothing outside that one file (plus two scale
constants and the DESIGN bullet) depends on the projection.

Deliberately not "true" isometric: a 2:1 dimetric projection (26.565° axes,
`dy = dx / 2`) is what games call isometric, aligns to whole pixels at every
zoom on the 4px size scale, and wastes half the vertical space of a true
30° projection. That is the whole trick.

## What is already right (keep untouched)

- `Garden::build` (`garden.rs:71`): one plant per note, bed per folder,
  order by `created` then name, leaves = distinct resolved incoming links
  (cap 12, self/broken ignored), adjacency in display order, deterministic
  per-path seed. The M14 gate semantics do not move.
- Encodings, one each, no new ones: height = note length (log curve,
  `stem_height`, `garden.rs:329`), leaves = references, colour =
  green-to-gray over 30 days since edit (`plant_color`, `garden.rs:975`),
  bed = folder.
- One GPUI canvas, theme colours only, 1px lines, nameplates as horizontal
  `div`s under the ground (`garden.rs:560`), status bar name/refs/edited
  (`garden.rs:686`), loading/empty/error states (DESIGN table), Garden as a
  singleton tab from palette + Home, vertical scroll only.
- `garden.rs` unit tests for reference counting, nameplate hit and status
  cap keep passing unchanged; only the layout/step/hit tests are rewritten.

## Geometry: folder bed becomes a soil plot

Each bed is one rhombus slab (a rectangle in iso space) with a short front
skirt; beds stack vertically down the scroll, separated by one gap. Inside
a bed, plants sit on a regular grid in plot coordinates `(col, row)`,
projected:

```
screen_x = origin_x + (col - row) * DX
screen_y = origin_y + (col + row) * DY - stem_height
DX = 4rem, DY = 2rem            (scale::X16 / scale::X8, on the 4px rhythm)
```

`DX` is also the plant pitch (one plant per tile, not per two): adjacent
anti-diagonals land `DX` apart horizontally and `DY` vertically, so a
nameplate of width `DX - scale::X2` and text height under `DY` cannot
overlap its neighbours. Nameplates stay horizontal screen text under the
plant base, on the existing `theme.background` mask — rotated text would be
unreadable and is the expensive part of every iso UI; skip it.

Plots keep the pane width (never horizontal scroll, never clip):

- Target shape is squarish for small beds: `cols = ceil(sqrt(n))`,
  `rows = ceil(n / cols)` — a 12-note folder is a neat 4x3 diamond plot,
  not a strip.
- A plot's screen width is `(cols + rows) * DX`, so the width budget is
  `max_sum = floor(available_width / DX)` (existing `content_width` logic,
  minimum window 640px included). Clamping `cols` down alone never fits a
  huge bed (the sum is smallest near square), so: `cols` =
  `min(ceil(sqrt(n)), max_sum - 1)` (at least 1), and
  `rows_per_chunk = max(1, max_sum - cols)`.
- A huge bed (1,000 notes in one folder) wraps into stacked plots under the
  same bed label, each chunk holding `cols * rows_per_chunk` plants.
  Pure function, no state.
- Reading order is row-major in plot coordinates; painter's order is
  increasing `col + row` (back rows first), so front plants always draw
  over back ones and the selected plant draws last.

Bed label (`folder - count`, 12px muted) sits in the gap above its first
plot, left-aligned as today. `Layout` keeps its current shape; `Spot`
gains plot `col`/`row` and a bed/plot index, `slot` becomes the fixed
`DX`, and `lines` (ground lines) become plot outlines.

## Painting (one canvas, batched, theme tokens only)

No new colours, no gradients, no shadows, no textures — DESIGN's flat,
square, one-accent world already says how an iso plot must be drawn:

- **Slab:** top face filled with `border` at low opacity over the pane
  background, front-left face darker, front-right face mid — three
  flat steps from one existing token, skirt depth `scale::X2`. Hairline
  `border` stroke around the top diamond. Tile edges: one batched hairline
  path for the whole garden (skip if the spike screenshot says it is busy
  at 1,000 notes; the outline alone is the fallback).
- **Plant:** stem stays a vertical screen-space line from the tile centre
  (vertical is correct in this projection) with the existing seeded lean,
  clamped so the tallest stem (`6.5rem` today) cannot swallow the row
  behind: cap at `scale::X16` and let `stem_height` keep its log curve
  below that. Leaves become small flat diamonds (rhombus polygons aligned
  to the plot axes) alternating along the stem — the current cubic leaves
  become rounded blobs in iso space and cost more path segments — keeping
  the polish round's spacing cap (short stems draw fewer, larger leaves).
  Flower stays the existing tip diamond, sized proportionally to the stem.
- **Batching (the "lightweight" requirement):** today `paint` issues two
  `paint_path` calls per plant (~2,000 at 1,000 notes). Rework batches by
  colour bucket into a handful of paths per frame total: the age fade is
  quantized to 8 steps between the fresh and stale endpoints, each step
  drawn twice (normal alpha, dimmed at 0.35 for non-selection), plus the
  selected accent bucket; linked plants use their normal bucket. Slab
  faces and outlines are one path each. The draw-call count becomes a
  property of the code structure, not of the vault size.
- **Roots:** on hover/focus only, as today. Same-plot neighbours get a
  two-segment ground route (along `col`, then along `row`) hugging the
  slab top; cross-plot neighbours get a straight ground line. Drawn after
  slabs, before plants, nameplates above all — the existing mask trick.
  Accent at 0.45 opacity, 1px, unchanged.
- **Selection:** the 4px accent square at the base becomes a 1px accent
  diamond outlining the selected tile plus the existing dimming of
  everything not selected or linked. One marker, iso-native.
- **Age fade** keeps the green hue and desaturates toward muted gray (the
  flat-garden polish; mixing hue toward the blue-gray muted foreground
  passes through teal at mid-age); it now reads as plant health on soil
  instead of ink on paper. No new encoding on the slab (no per-bed
  tinting: that would spend the one accent).

Light and dark both come from the same tokens/opacity steps; both are
screenshot-gated. If a step lacks contrast in one mode, adjust that opacity
bucket only — new hex values in `garden.rs` are a review failure.

## Interaction (unchanged feel, iso geometry)

- Click/Enter opens the note; the hit area is the nameplate rect **or** the
  plant's tile diamond (`|dx|/DX + |dy|/DY <= 1` around the base) **or** its
  stem column, front-most plant wins (test spots in reverse painter order).
- Arrows move to the nearest plant centre in that screen direction
  (right = visually right, which in plot space is `+col`/`-row`). This
  replaces the row/column stepping in `Layout::step` with one nearest-
  neighbour scan over spots — simpler, and it handles plot-chunk gaps for
  free. O(n) per keypress at n=1,000 is nothing. Score candidates in the
  direction half-plane by `perp * 2 + primary`, ties by smaller primary,
  then by axis preference (`+row` for Down, `+col` for Right) so the four
  keys stay distinct where both iso axes descend.
- Existing behaviours carry over by construction: first arrow selects an
  end plant, mouse hover clears when the keyboard takes over, selection
  scrolls into view (uses `spot.top/base`, unchanged fields), Escape
  closes, refresh after save/rename/trash reloads the same `Garden`.
- No hover motion, no animation: DESIGN's motion section stays true.

## Useful, concretely

The Garden earns its place as a map, not a picture, so these are acceptance
criteria, not decoration:

1. Every note is findable by eye: every plant has its nameplate, and no two
   nameplates overlap at 1, 12 and 100 notes, at minimum (640px) and wide
   windows. (If a screenshot breaks this, the fix is inside the same task:
   widen pitch via `DX`, never drop plates.)
2. Every encoding from M14 survives the projection and is stated in the
   status bar exactly as today: size→height, refs→leaves, age→fade,
   folder→plot, links→roots on selection.
3. Keyboard-only round trip works: open from palette, arrows to a plant,
   roots show its neighbours, Enter opens it — covered by the existing
   `garden_tab` UI tests plus new step tests.
4. 0 / 1 / 12 / 100 / 1,000-note vaults open without lag (M14 gate wording
   kept): batched painting, layout recomputed only from `(garden, width,
   rem)` as today, no per-plant widgets added (nameplate `div`s are the
   existing ones, repositioned).
5. Loading / empty (`No plants yet` + New note) / error + Retry states are
   byte-identical to today.

## Work, in shippable slices

### M25-001 Iso plots (layout + slab)

Rework `Layout::compute`, `Spot`, `step`, `hit` and the slab/nameplate
positioning in `garden.rs`; add `DX`/`DY` to `scale.rs` (rhythm test must
pass). Plants still drawn as today's stems/leaves, now on projected spots —
ugly but correct, proving geometry alone. Pure-function tests: plot fits
content width for n in 0..=1,000 across widths (640 / 1200 / zoomed rem);
chunking keeps every plant inside its plot; painter order is monotonic in
`col + row`; arrow stepping reaches the expected iso neighbours; diamond
hit picks the front plant. Screenshot gate: 1- and 12-note vaults,
light + dark, no overlapping nameplates.

### M25-002 Iso plants (paint)

Diamond leaves/flower, slab faces, batched paths by colour bucket, iso
roots, selected-tile diamond. Delete the per-plant `paint_path` calls and
the cubic leaf path. Gate: 100- and 1,000-note screenshots (batched paint,
no lag on arrow walk), roots and dimming screenshot on keyboard focus,
`./scripts/check.sh` green, existing `garden_tab` tests green.

### M25-003 Docs

Rewrite the Garden bullet in `docs/DESIGN.md:163` (plots, 2:1 projection,
pitch, batched paint, diamond selection), one line in `docs/PLAN.md` M14
row if the gate text needs it, task Results with screenshot evidence.
`scripts/status.sh` gains the three tasks when they are created (one
phase ahead, per AGENTS.md).

Each task: branch `task/M25-00x-<slug>`, `nix develop -c ./scripts/check.sh`
green, ff-only merge. No `app-core`, index, theme-token or dependency
change in any slice; `app-ui/src/shell/garden.rs` is the only code file
besides `scale.rs`.

## Risks and fallbacks

- **Nameplate collisions** are the main neatness risk; the pitch math above
  says they cannot overlap, and M25-001's screenshot gate verifies it
  before any paint work lands.
- **Tall plants occluding back rows** at the size cap — thin stems and
  painter order make this acceptable; the cap is the mitigation, tuned
  from the 100-note screenshot, not by adding LOD.
- **Contrast of the three slab steps** in light mode — opacity buckets are
  the only knob; screenshot-gated in both modes.
- **Fallback:** reverting either slice restores today's flat beds; the
  model (`Garden::build`) and all non-`garden.rs` wiring are untouched, so
  there is no data or navigation risk at any point.

Skipped, on purpose: zoom/pan/rotate, drag planting, search/filter,
settings, animation, sprite assets, per-note decorations beyond the
existing seed jitter, and any persistence of garden layout.

shortcut: plots are recomputed from the loaded garden on every render, upgrade when a profiled 1,000-note vault shows layout cost on the frame path.
