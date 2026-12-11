---
id: M9-005
title: Live Preview polish — caret reveal and readable width
phase: M9
status: doing
depends_on: [M9-004]
branch: task/M9-005-live-preview-polish
---

## Goal

Close the two Live Preview gaps users hit every day: the formatting markers of the
construct under the caret must come back so they can be edited or deleted, and the View
menu must own a persisted readable-width toggle that centers and pads note text instead
of always painting it edge to edge.

## Context

- M9-003/004 shipped zorite Live Preview. Its scanner marks `**`, `*`, `~~`, `` ` ``,
  `<u>` and `<mark>` with `always_hide`, so those markers never reveal, even with the
  caret inside the construct. Obsidian reveals the construct's source on caret, and that
  is the only way to remove the markers from the keyboard.
- The renderer's per-construct reveal already works for structural constructs (links,
  headings, math): `hidden_runs` reveals adjacent marker spans when `construct_at` covers
  the caret. Formatting markers only need to stop opting out of that path.
- `Layout` persists the sidebar, status bar and sidebar side as `key=value` lines in the
  state directory. Readable width belongs in the same file, with the same defaults and
  tests.
- The reading view already centers a 672px column (`max_w(rems(42.))`, `px_8`). The
  editing surface uses the full pane width with `px_3`; a shared measure keeps the two
  modes visually consistent.

## Scope

In:

- Patch `vendor/zorite-editor` so formatting markers reveal with the caret's construct,
  keeping the existing delete-pair, formatting-toggle and selection behavior. Record the
  delta in `PATCH.md` and amend D-0044.
- Update zorite's marker-reveal tests to the new behavior.
- Add `Layout::readable_width` (default on), parse/encode/save it, and cover the
  round-trip.
- Add a View menu item, "Readable line width", checked when on; persist the toggle.
- Render Live, Source and Reading through one measure: centered `42rem` column with
  `px_8` when on; the current full-width `px_3` layout when off. Keep the caret in view
  after a toggle and the reading scroll position intact.
- Update `docs/DESIGN.md` for the option and run the standard gate plus X11 evidence for
  caret reveal and both widths.

Out:

- Images, math, Mermaid, transclusions, property panels, spell-check, custom themes.
- Keymap defaults, tabs, splits, drag-reorder.
- Any second editor or a second parser.

## Acceptance criteria

- [ ] With the caret inside `**hi**`, the buffer shows `**hi**`; moving the caret out
      hides them again. Italic, strike, inline code, underline and mark behave the same.
      Tests: zorite `hidden_runs` and `formatting_markers_*`.
- [ ] View → Readable line width is present, checked by default, and toggling it centers
      or uncovers note text in Live, Source and Reading.
- [ ] The choice survives a restart through the layout file; the default stays readable
      width for an older layout file that predates the key.
- [ ] Full-width mode keeps the current padding and caret/scrolling behavior.
- [ ] `./scripts/check.sh` passes and X11 evidence records the revealed markers and both
      widths.

## Verification

```
nix develop -c cargo test -p zorite-editor
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m9-005-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m9-005-vault
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: cut after M9-004. The vendored zorite source and the uncommitted
  M9/M14 working tree were present on `main`; committed as the baseline before starting
  this task.

## Result
