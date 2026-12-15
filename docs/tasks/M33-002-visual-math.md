---
id: M33-002
title: Visual math editor: fill boxes in the typeset formula, LaTeX kept in sync
phase: M33
status: done
depends_on: [M33-001]
branch: task/M33-002-visual-math
---

## Goal

Someone who knows no LaTeX builds a formula the way Word's equation editor works: they
type into the typeset formula itself, structures appear as empty boxes to fill, and the
formula grows as they please (nest, add matrix rows and columns). People who know LaTeX
keep the source box; the two stay in sync. The note still stores plain `$$…$$`.

## Context

- M33-001 built the math form (`app-ui/src/shell/math_form.rs`), the renderer
  (`math.rs`) and the gallery (`math_palette.rs`). D-0060 rejected a 2-D editor for that
  task; the user now asks for it (2026-12-15), recorded as an update to D-0060.
- No new dependencies: the formula is typeset by the same `ratex` path. The caret and
  the box highlight are drawn as LaTeX (`\textcolor`, zero-width rules); a click is
  mapped back to a box by a second layout pass that colours each atom with its own id.

## Scope

In:

1. `math_tree.rs` (pure): a formula tree (rows of atoms; fraction, roots, scripts, big
   operators, delimiters, accents and fonts, text, matrices and other `\begin`
   environments, unknown commands kept as raw atoms), a parser for LaTeX into it, a
   serialiser back, a cursor (row path + index) and the edits: insert, `/` fraction from
   the previous term, `^` `_`, gallery structures at the caret, arrows across and into
   structures, Up/Down between stacked boxes, Tab / Shift+Tab across boxes, Backspace and
   Delete (empty structures go, full ones are stepped into), matrix add/remove row and
   column, and Word-style autocorrect (`\name` + space, `<=`, `>=`, `!=`, `->`, `=>`).
2. Visual surface in the form: the typeset tree with a caret and the active box marked;
   focusable, keyboard as above, click to place the caret; the gallery inserts there.
3. Sync: a visual edit rewrites the source box; a source edit re-parses into the tree.
4. Tests: parser/serialiser round-trip (proptest), each edit, and shell tests for building
   `\frac{a}{b}` and a matrix without typing LaTeX.

Out: selection inside the visual editor (the source box has it), drag and drop, inline
`$…$` from a selection.

## Acceptance criteria

- [x] Insert opens on the visual editor; typing `1/2` shows ½ with the caret after the 2.
- [x] Clicking Fraction shows two empty boxes; typing fills the top, Tab or Down the
      bottom; Right leaves the fraction.
- [x] `x^2` and `a_i` build scripts; `\alpha` + space becomes α; `<=` becomes ≤.
- [x] A 2×2 matrix can grow to 3×3 and shrink back from buttons; Enter adds a row.
- [x] Clicking a box in the typeset formula puts the caret there.
- [x] Backspace removes an empty structure; in a full one it steps in.
- [x] Editing the LaTeX box updates the visual formula and the other way round; LaTeX the
      tree cannot model stays editable as a raw atom and round-trips unchanged.
- [x] Saved notes stay plain `$$…$$`.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui math
nix develop -c ./scripts/check.sh
```

UI evidence under Xephyr: build a fraction, a root, a matrix grown to 3×3, click into a
box, switch theme.

## Log

- 2026-12-15 agent: started from the user's request ("both: type LaTeX, and fill boxes
  like Word"); recorded as an update to D-0060, no new dependency.
- 2026-12-15 model: `math_tree.rs`, a formula tree with one `Group { kind, slots }` for
  every structure, a lexer/parser that never fails (unmodelled LaTeX becomes `Raw`), a
  writer with three decorations (plain, visual caret and boxes, hit colours) and the
  edits. 11 unit and property tests (round trip to a fixed point, random edit sequences
  keep a valid caret; 3,000 cases clean).
- 2026-12-15 spike: ratex supports `\textcolor`, `\color`, `\mathrlap`, `\rule` and
  `\square`; atom ids survive as display-list colours, so `math::hit_test` maps a click
  without font metrics (a numerator/denominator test proves it).
- 2026-12-15 form: the preview became the visual editor (focus, keys, click, grid bar),
  source box under it, gallery targets whichever was used last. The kit's root binds Tab
  to focus cycling, so the editor binds `MathNextBox` / `MathPreviousBox` in its own key
  context.
- 2026-12-15 UI under Xephyr (debug build): typed `x=(-b+-\sqrt b^2→-4ac→)/2a` and got
  the quadratic formula with no LaTeX typed; Matrix 2×2 filled cell by cell with Tab;
  clicked `b` to re-enter the matrix, Add column, typed `x`; reopened a saved formula
  seeded in the visual editor, End, `+1/n`. Found and fixed from it: Tab moved focus to a
  button (key context fix), gallery `{}` cells were wrappers Tab landed outside (cells
  and `[…]` indexes unwrap a lone `{…}`), ratex drops a last row whose final cell is
  empty (cells written `{}`, and padded at render so older notes and hand-written LaTeX
  draw too), Save left the caret on the closing fence so the block showed raw (it now
  lands on the next line; also in M33-001's edit path), and the hint line wrapped into
  the tabs (shortened, no shrink).
- 2026-12-15 tests: 41 math tests in `app-ui` (model, renderer, 23 shell tests including
  typing a fraction without LaTeX, gallery box by box, a matrix grown and shrunk, a click
  into a box, Tab across boxes, source ↔ visual sync).

## Result

Done. The math form opens on a visual editor: people type into the typeset formula and
fill boxes like Word's equation editor (`/`, `^`, `_`, `\name`+Space, `<=` and kin,
arrows, Up/Down, Tab, click, Backspace), grow matrices and multi-line blocks from buttons
or Enter, and pick structures and symbols from the gallery. The LaTeX box sits under it
and stays in sync both ways; notes still store plain `$$…$$`.

Known limits: no selection inside the visual editor (use the LaTeX box), typed text comes
from key events so dead keys and IME composition do not reach it (marked `shortcut:` in
`math_form.rs`), and click hit-testing estimates glyph boxes from origin and scale
(`shortcut:` in `math.rs`).
