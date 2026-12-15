# D-0060: Math typeset with ratex-svg, edited in a pane-scoped form

- Status: accepted (approved by the user, 2026-12-15)
- Date: 2026-12-15
- Task: M33-001

## Context

Zorite detects `$$…$$` and `$…$` math, reserves its layout and emits `EditMath` /
`MathMenu`, but draws a formula only through a host-supplied raster provider. Until now
ksic installed none, so formulas showed as raw source and `EditMath` was stepped over.
Students write maths in notes; it should render, and there should be a way in for people
who do not know LaTeX by heart.

Rejected: a webview or KaTeX in JS (a browser in the app), `typst` (large), a true 2-D
structural editor (several sessions, and zorite's seat protocol for it is unused).

## Decision

1. **Renderer: `ratex-svg` 0.1.16 (MIT) with `ratex-parser` / `ratex-layout`, exact
   pins, `embed-fonts`, no `mhchem`.** The SVG goes through the `resvg` gpui already
   links (`SvgRenderer::render_single_frame`, which rasterises at 2×), so there is no
   second rasteriser: `ratex-render` would add `tiny-skia 0.11` and `png 0.17` next to
   the locked versions. Glyphs are outlines from the embedded KaTeX fonts (OFL, ~275 KB);
   `ratex-unicode-font` only looks at system fonts, lazily, for a character KaTeX lacks.
   Formulas are typeset in the theme's text colour at 1.21 × the zoomed note size and
   cached by source; a theme or zoom change clears the cache.
2. **Zorite patch 5** (`vendor/zorite-editor/PATCH.md`): a right-click row "Insert math
   block" under "Turn into" that emits `EditorEvent::InsertMath`; `EditMath` gains
   `pointer: bool` (a click or `edit_math_at_caret`, not an arrow or word-jump); and
   `MathMenu` gains the block `range`, so the host edits the block that was clicked even
   when two share their LaTeX.
3. **The math form is a pane-scoped form** over the note, like the event form: 32 rem,
   the same title, footer order and button variants, no backdrop dismiss (it holds a
   draft). LaTeX source, a live preview, and a gallery of structures and symbols whose
   empty `{}` groups are Tab stops. Ctrl/Cmd+Enter commits, Enter is a newline. It
   writes plain `$$…$$` Markdown through the editor's `replace_range`, so undo, saving
   and the file stay exactly as typed text would be.

## Consequences

- 12 new small crates (the `ratex-*` family, `ab_glyph`, `owned_ttf_parser`,
  `regex-lite`, `system-fonts`, `unicode-normalization`), all MIT/Apache.
- A vault with no math pays nothing at run time: nothing is typeset until a formula is
  painted or the form opens.
- Rendering is synchronous on the UI thread (about 1 ms a formula in a debug build);
  a note with hundreds of formulas would want a background pre-render.
- Inline `$…$` reuses the display-style raster scaled to text size, as zorite does, so
  a large operator inline is drawn in display style.
- A fourth zorite delta to re-apply on a bump; drop it when upstream ships an insert hook
  and the pointer flag.

## Update 2026-12-15 (M33-002)

The user asked for a Word-style editor for people who do not know LaTeX, so the 2-D
structural editor rejected above was built after all, without a new dependency and
without zorite's in-place seat: the form's preview became the editor. `math_tree.rs`
parses LaTeX into rows of atoms and boxes and writes it back; the caret and empty boxes
are LaTeX decorations typeset by the same `ratex` path, and a click is mapped by a
second layout that colours atom `n` with `#n`. The LaTeX source box stays beside it and
the two stay in sync. LaTeX the tree cannot model is kept as raw atoms. Empty grid cells
are written `{}` (and padded at render), because ratex drops a last row ending in an
empty cell.
