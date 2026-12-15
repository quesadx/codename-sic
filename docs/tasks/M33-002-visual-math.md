---
id: M33-002
title: Visual math editor: fill boxes in the typeset formula, LaTeX kept in sync
phase: M33
status: doing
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

- [ ] Insert opens on the visual editor; typing `1/2` shows ½ with the caret after the 2.
- [ ] Clicking Fraction shows two empty boxes; typing fills the top, Tab or Down the
      bottom; Right leaves the fraction.
- [ ] `x^2` and `a_i` build scripts; `\alpha` + space becomes α; `<=` becomes ≤.
- [ ] A 2×2 matrix can grow to 3×3 and shrink back from buttons; Enter adds a row.
- [ ] Clicking a box in the typeset formula puts the caret there.
- [ ] Backspace removes an empty structure; in a full one it steps in.
- [ ] Editing the LaTeX box updates the visual formula and the other way round; LaTeX the
      tree cannot model stays editable as a raw atom and round-trips unchanged.
- [ ] Saved notes stay plain `$$…$$`.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui math
nix develop -c ./scripts/check.sh
```

UI evidence under Xephyr: build a fraction, a root, a matrix grown to 3×3, click into a
box, switch theme.

## Log

## Result
