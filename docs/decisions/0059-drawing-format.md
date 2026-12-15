# D-0059: Drawings are SVG files with the scene embedded

- Status: accepted (the user delegated the format choice and asked for the safest option)
- Date: 2026-12-15
- Task: M35-001

## Context

ksic gets a drawing tool: sketches today, flowcharts and UML-style diagrams later. A drawing must stay
editable, so a bitmap is out. It must not trap the user, so the file has to open outside ksic. It must be cheap in
RAM and speed (RAM.md: 16 MB idle), so no new always-on state and no heavy dependency.

Compared: CBOR or MessagePack (binary: git cannot diff it and no other tool opens it; drawings are a few KB so the
size win is moot), PNG with an embedded scene (a bitmap), draw.io or Excalidraw JSON (large, moving schemas),
JSON Canvas (cards and links between notes, no freehand), SVG with the scene embedded (the `.drawio.svg` and
`.excalidraw.svg` approach).

## Decision

- **A drawing is a plain `name.svg` in the vault.** It renders in any browser, viewer or editor. ksic also stores the
  exact scene as JSON in `<metadata id="ksic-scene">`, so reopening is lossless and needs no SVG parser.
- **Identity is the content, not the name.** The root element carries `data-ksic="1"` as its first attribute, so the
  vault walk recognises ksic's files by reading the first 512 bytes of each `.svg`. An SVG without the marker is a
  foreign image: never listed, never opened for editing, never rewritten. If another tool strips the marker, the
  file simply stops being claimed.
- **Outside-edit guard.** The root carries `data-ksic-h`, the blake3 of the drawn markup. If the markup no longer
  matches the hash on open, another tool edited the file; ksic says so and offers *Save as copy* or *Overwrite*
  before it replaces anything.
- **The scene JSON escapes `<`, `>` and `&` as `<`, `>`, `&`.** That is valid JSON and valid XML text, so
  no CDATA or XML parser is needed. The SVG is plain markup (rect, ellipse, polygon, polyline, path, text), colours
  are fixed hex on a white background rect, and arrowheads are paths, not `<marker>`s, so every renderer agrees.
- **Forward compatibility.** `v` is the schema version. Unknown fields and unknown element kinds are kept as raw JSON
  and written back; a file with a newer `v` than ksic knows is refused with a message and never rewritten.
- **A new pure crate `app-draw`** (no GPUI, no I/O; `serde`, `serde_json` and `blake3`, all already in the tree)
  holds the scene, codec, hit-testing, the editing state machine and undo. `app-core` depends on it for the marker
  sniff only. `app-ui` paints and routes input.
- **Saving is automatic.** A drawing is written about a second after the last change, on Ctrl+S, when its tab
  closes and when the app quits, always through the atomic write and the on-disk hash check notes use. A drawing
  therefore never holds unsaved work across a close, and needs no Save/Discard/Cancel dialog.
- **Undo is structural sharing**, not snapshots of copies: elements live in `Arc`s, a snapshot is a vector of
  pointers, so 100 steps of a 5,000-element drawing cost about 4 MB.

## Consequences

Any tool can show or convert a drawing; a user who leaves ksic keeps a normal SVG. The cost is that the scene is
stored twice (JSON and markup), about 2x the bytes of a few KB. A file edited elsewhere always raises the guard even
for a cosmetic re-save (Inkscape reformats), which errs on the safe side. Text width is estimated in the file
(there are no font metrics in a pure crate), so free text boxes in other viewers may differ by a few pixels. Revisit
if drawings reach megabytes (compress or drop the markup duplication).
