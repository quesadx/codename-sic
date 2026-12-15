# D-0062: Drawing format additions

- Status: accepted (the user delegated format decisions and asked for the safest option)
- Date: 2026-12-15
- Task: M35-009

## Decision

D-0059 stays valid: `v` stays 1, every new field is optional and omitted at its default, so
existing drawings read and write byte-for-byte identically (proved by
`app-draw/tests/fixtures/legacy.svg`). Older ksic builds keep unknown element fields in
`extra` and unknown root keys untouched, but draw without them.

Root (`<metadata id="ksic-scene">` JSON):

| Field | Type | Default / omission | Meaning |
|---|---|---|---|
| `grid` | bool | omitted when false | Show the 20-unit dot grid and snap to it |

Element fields added to `app-draw::Element`:

| Field | Type | Default / omission | Meaning |
|---|---|---|---|
| `stroke` | palette index 0-13 | absent falls back to `color` | Stroke colour; transparent is `13` |
| `bg` | palette index 0-13 | absent falls back to the stroke colour | Fill/background colour |
| `dash` | `"dashed"`, `"dotted"` | omitted (`solid`) | `stroke-dasharray` pattern; shared `dash_pattern` |
| `opacity` | integer 0-100 step 10 | omitted means 100 | Element opacity (`<g opacity>` / alpha) |
| `fill_style` | `"hatch"`, `"cross-hatch"` | absent with `fill` means solid | Fill style; none is `fill: false`; hatch lines from `hatch_segments` |
| `head_start` | `"none"`, `"arrow"`, `"triangle"`, `"dot"`, `"bar"` | absent means none | Arrowhead at the start |
| `head_end` | same | absent means `"arrow"` | Arrowhead at the end |
| `arrow_type` | `"curved"`, `"elbow"` | omitted (`straight`) | Arrow path: straight, sampled quadratic or orthogonal elbow (at most two bends, computed from endpoints) |
| `bend` | `[x, y]` scene coords | absent uses the default curved control point | Quadratic control point of a curved arrow |
| `font_family` | `"mono"`, `"serif"` | omitted (`sans`) | Text family; SVG generic families |
| `text_align` | `"left"`, `"center"`, `"right"` | absent keeps legacy (labels centre, free text left) | Text/label alignment |
| `text_size` | 0-3 | absent uses legacy `size` index | S/M/L/XL (`16, 22, 32, 48`) decoupled from stroke width |
| `angle` | radians, rounded 0.01 | omitted when 0 | Rotation of boxes and text about their centre; SVG `transform="rotate(deg cx cy)"`; lines/arrows/pen rotate their points instead |

The palette (`PALETTE`, append-only; index 0 stays ink) gained indices 6-12 (yellow, lime,
teal, cyan, pink, brown, grey) and index 13 (`TRANSPARENT`).

## Consequences

Older builds open new files but draw them without the new fields (unknown fields survive a
save by that build). New builds read old files unchanged. `app-draw/tests/roundtrip.rs`
proptests every new field and the legacy and showcase fixtures round-trip byte-identically.
`to_svg_with`/`ExportOptions` produce clean sharing SVGs without the ksic marker, hash or
metadata.
