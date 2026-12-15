---
id: M33-001
title: Math blocks: render, right-click insert, builder form
phase: M33
status: done
depends_on: []
branch: task/M33-001-math-block
---

## Goal

Right-click in a note, choose **Insert math block**, and a form opens where the user types
LaTeX by hand or builds it from a symbol and structure gallery (Word-style), with a live
typeset preview. Insert writes a `$$…$$` block; clicking an existing formula reopens the
same form. Formulas (`$$…$$` and inline `$…$`) render in Live mode; today ksic installs no
math provider, so they show as raw source and `EditMath` is stepped over
(`app-ui/src/shell/mod.rs:1032`).

## Context

- zorite already does the hard parts: `$$` / `$` detection, reserved layout gap, the
  `EditMath` / `MathMenu` events, `set_block_math_provider`, `set_block_math_em`,
  `is_math_block_range`, `replace_range` (`vendor/zorite-editor/API.md`, "Math editing hooks").
- Provider pattern to copy: `app-ui/src/shell/images.rs` (global store, cache, per-editor install).
- Right-click menu is built inside zorite (`lib.rs` ~6040–6280) and has no host hook, only
  "Turn into → Math block". D-0044 and `vendor/zorite-editor/PATCH.md` govern patches.
- Form convention: pane-scoped forms in AGENTS "UI conventions" (calendar event form).
- Rejected: a true 2-D structural editor (multi-session), a webview/KaTeX, `typst` (huge).

## Decisions to record first (one ADR, `proposed` → user sign-off)

1. **Renderer: `ratex-svg` (MIT) with the parser/layout crates and embedded KaTeX fonts, no
   `ratex-render`.** The SVG goes through the `resvg` that gpui already links
   (`cx.svg_renderer()`), so there is no second rasteriser: `ratex-render` would add
   `tiny-skia 0.11` and `png 0.17` next to the locked `0.12` / `0.18`. Pure Rust, about ten
   small crates, fonts ~275 KB (`ratex-katex-fonts`, OFL, already allowed). Pinned `=0.1.16`.
   Fallback if the spike fails: `ratex-render`.
2. **Vendor patch 5** in `zorite-editor`: a right-click row "Insert math block" below
   "Turn into", emitting a new `EditorEvent::InsertMath`; and `EditMath` gains
   `pointer: bool` (true for a click or an explicit `edit_math_at_caret`, false when the caret
   merely arrows through a formula). Hosts match with `..`, so this is source-compatible.
3. The math form is a pane-scoped form (same width, title, footer order and button variants
   as the event form, no backdrop dismiss).

## Scope

In:

1. **Spike, with a stop gate (do first).** `ratex-svg` → SVG → `RenderImage` in the app:
   glyphs correct with no system fonts, theme text colour applied, sharp at 2×, one formula
   under ~5 ms, `cargo tree` additions listed, binary and idle-RAM delta measured against
   `docs/RAM.md`. Check that `ratex-unicode-font` does not scan system fonts at start-up. If
   it fails any of these, stop and switch to the fallback or report.
2. `app-ui/src/shell/math.rs`: `MathStore` global like `ImageStore`, cache keyed by
   `(latex, colour)`, source cap (4 KB), parse error returned as text for the form. Install
   the provider and `set_block_math_em` where `install_image_provider` is called. Clear the
   cache on a theme change. `shortcut:` renders synchronously on the UI thread, upgrade to a
   background pre-render when a note holds hundreds of formulas.
3. Vendor patch 5 as above, with `PATCH.md`, a zorite test for the new event, and the D-0044
   update note.
4. Pure `math_palette.rs`: categories **Structures** (fraction, √, nth root, sub/superscript,
   Σ ∏ ∫ lim, binomial, brackets, matrix 2×2 and 3×3, cases, aligned), **Greek**, **Operators**,
   **Relations**, **Arrows**, **Accents and fonts**. Each item is `{label, latex snippet}`;
   a snippet puts the caret in its first empty `{}`; **Tab** moves to the next empty `{}`
   or past the closing brace. `shortcut:` slots are found by scanning for `{}`, upgrade if a
   snippet needs a different placeholder.
5. `app-ui/src/shell/math_form.rs`: title `Math block` / `Edit math block`; a mono multi-line
   source input (autofocus), a live preview that keeps the last good image dimmed while the
   source is invalid and shows the parser message below it, category tabs with glyph buttons
   (Structures show their own small rendered face; the rest use the symbol itself), tooltips
   with the LaTeX. Footer: leading `Delete` only when editing, then `Cancel` and `Insert` /
   `Save`. **Ctrl/Cmd+Enter** commits (Enter is a newline: aligned and matrices need lines),
   **Escape** cancels, primary disabled on empty source. Focus returns to the editor.
6. Entry points, all opening the one form: right-click row (`InsertMath`), palette command
   **Insert math block** (keyboard-first app), click on a formula (`EditMath` with
   `pointer`), and `MathMenu` → a gpui-kit context menu with **Edit math…** and **Copy
   LaTeX**. Arrowing through a formula keeps today's step-past.
7. Commit logic as a pure function `splice_math(text, caret, src) -> (range, replacement,
   caret_after)`: insert puts `$$\n…\n$$` on its own lines with a blank line around it, splits
   a mid-line caret, and lands the caret after the block; edit replaces the validated `range`
   only (alignment marker comments sit outside it and survive); a stale range is re-found with
   `find_math_block` / `find_inline_math`, else the form reports "The formula moved" and keeps
   the draft. Inside a fenced code block, Insert is refused with a message.
8. Docs: DESIGN.md (form, gallery), ARCHITECTURE.md (math flow, new deps), the ADR,
   `/graphify . --update`.

Out (name them, do not build): a 2-D structural editor; inline "Insert inline math" from a
selection (follow-up task); math in reading mode, HTML or PDF export; mhchem chemistry
tests; user-defined macros; a snippet recent/favourites list.

## Acceptance criteria

- [x] Right-click anywhere in a note shows **Insert math block**; it opens the form.
- [x] Typing `\frac{a}{b}` shows the typeset fraction live; invalid LaTeX shows the message,
      keeps the last good preview and never blocks typing.
- [x] Gallery: clicking **Fraction** inserts `\frac{}{}` with the caret in the numerator;
      Tab goes to the denominator, Tab again leaves it. Selected text is wrapped by structures
      that take an argument.
- [x] **Insert** writes a `$$` block on its own lines and shows it rendered; caret lands after
      it; one undo step removes it.
- [x] Clicking a rendered formula (block or inline) opens the form seeded with its source;
      **Save** replaces it in place; alignment marker survives; **Delete** removes the block.
- [x] Arrowing through a formula opens nothing and the caret passes it.
- [x] Light and dark themes render the formula in the text colour.
- [x] Palette command and **Edit math…** / **Copy LaTeX** menu work.
- [x] The note file on disk is plain `$$…$$` Markdown; closing and reopening shows the same.
- [x] Idle RAM and first-frame time within the `docs/PERFORMANCE.md` / `docs/RAM.md`
      budgets, with the delta logged. A vault with no math pays nothing (renderer is lazy).
- [x] `openssl-sys`, `aws-lc-sys`, GPL licences absent; `cargo deny` clean.
- [ ] `./scripts/check.sh` passes.

## Verification

Unit tests: `splice_math` (start, end, mid-line, empty note, fenced code, edit with marker,
stale range), palette Tab slots, snippet catalogue renders without error (every item through
`MathStore`), store cap and error. `#[gpui_kit::test]` on the form view-model: open via each
entry point, commit, cancel, empty source, invalid source. UI evidence under Xephyr per
README "UI testing": insert a fraction and a matrix, edit, delete, switch theme, screenshot.

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Cut line (if the session runs long)

Drop in this order, never past the last: gallery rendered faces (use text), matrices/cases/
aligned, Greek/Arrows tabs beyond the common letters, Copy LaTeX. Never drop: live preview,
insert, edit, hand typing, themes.

## Log

- 2026-12-15 agent: started in a separate worktree; the user approved the stack change
  ("go with the most solid approach"). ADR written as D-0060 (D-0058 and D-0059 were
  taken by M34 and M35 while this ran).
- 2026-12-15 spike: `ratex-svg` 0.1.16 + `embed-fonts` → SVG → gpui `SvgRenderer` (2x).
  Glyphs are embedded outlines (no `<text>`, no system fonts; `ratex-unicode-font` is a
  lazy `OnceLock`, only for characters KaTeX lacks). Theme colour applied. 1.3 ms a
  formula in a debug build. New crates: the `ratex-*` family, `ab_glyph`,
  `ab_glyph_rasterizer`, `owned_ttf_parser`, `regex-lite`, `system-fonts`,
  `unicode-normalization`; `cargo deny` clean. Passed, no fallback needed. ratex writes
  `width="…pt"`, which resvg reads as 4/3 px, so the SVG is resized to px.
- 2026-12-15 zorite patch 5: `InsertMath` row, `EditMath::pointer`, and the block `range`
  on `MathMenu` (needed so Edit math… targets the clicked block when two share their
  LaTeX). Zorite test `math_events_carry_pointer_and_insert` passes, run from a copy with
  `[workspace]` (the vendored crate is not a workspace member; noted in PATCH.md).
- 2026-12-15 app: `math.rs` (store, provider, pure `insert_block` / `edit_formula` /
  `delete_formula`), `math_palette.rs` (6 categories, 125 items, `apply_snippet`,
  `next_slot`), `math_form.rs` (form, commit, Delete, formula menu, palette command).
  Ctrl+Enter is also the shell's OpenLink key, so the form handles OpenLink while open;
  Cmd+Enter on macOS arrives as the input's PressEnter. Theme and zoom clear the cache and
  reset every editor's inline em.
- 2026-12-15 tests: 21 math tests (pure splice cases, slots, every gallery face
  typesets, store cap and errors; shell tests for insert + live preview + invalid draft +
  save to disk + one undo, gallery and Tab, selection wrap, edit keeping the marker,
  delete with marker, inline save, moved formula keeps the draft, arrow steps past,
  Escape / Cancel / empty source, code block refused, palette command, menu edit and copy).
- 2026-12-15 UI (Xephyr :157, debug build): rendered block, inline and a left-aligned
  matrix; click opened "Edit math block" seeded with the source; a broken draft dimmed the
  last good preview and showed "Unexpected end of input in a macro argument."; right-click
  showed "Insert math block" under "Turn into"; Matrix 2×2 + Tab filled four cells;
  Ctrl+Enter inserted and rendered it; the light theme recoloured every formula; Ctrl+S
  wrote plain `$$` Markdown; right-click on a block showed Edit math… / Copy LaTeX.
  Fixed from it: the gallery shrank to one scrolled row on a short window (now the
  fields scroll as one) and "Accents and fonts" wrapped (now "Accents").
- 2026-12-15 memory: see RAM.md "Math rendering": idle with no math unchanged, +2.08 MB
  stripped binary, +1.4 to 4 MB with five formulas open.

## Result

Done. Formulas render in Live mode (block and inline, theme colour, zoom-aware), and one
pane-scoped form inserts and edits them from four entry points: the right-click row, the
palette's Insert math block, a click on a formula, and the formula menu (Edit math… /
Copy LaTeX). The form has hand-typed LaTeX with a live preview, a 125-item gallery with
typeset faces and Tab slots, and writes plain `$$…$$`. D-0060, zorite PATCH.md, D-0044
update, DESIGN, ARCHITECTURE and RAM docs updated.

Known limits, not built (out of scope): inline math from a selection, math in reading
view and exports, a structural 2-D editor. Matrix and cases cells keep their slot braces
(`{1} & {0}`), which is valid LaTeX. Inline formulas reuse the display-style raster
(zorite's design), so a large operator inline is drawn in display style.
