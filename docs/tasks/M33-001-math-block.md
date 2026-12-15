---
id: M33-001
title: Math blocks: render, right-click insert, builder form
phase: M33
status: doing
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
- [ ] Idle RAM and first-frame time within the `docs/PERFORMANCE.md` / `docs/RAM.md`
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

## Result
