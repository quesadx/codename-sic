---
id: M9-005
title: Live Preview polish — caret reveal and readable width
phase: M9
status: done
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

- [x] With the caret inside `**hi**`, the buffer shows `**hi**`; moving the caret out
      hides them again. Italic, strike, inline code, underline and mark behave the same.
      Tests: zorite `hidden_runs` and `formatting_markers_reveal_with_caret`; X11
      `/tmp/opencode/sic-m9-005-reveal.png`, `sic-m9-005-rendered.png`, and
      `sic-m9-005-marker-delete.png` (backspace removes a revealed `*`, not the body).
- [x] View → Readable line width is present, checked by default, and toggling it centers
      or uncovers note text in Live, Source and Reading. X11:
      `sic-m9-005-view-menu.png`, `sic-m9-005-reveal.png`,
      `sic-m9-005-source-centered.png`, `sic-m9-005-reading-centered.png`,
      `sic-m9-005-full-width.png`.
- [x] The choice survives a restart through the layout file; the default stays readable
      width for an older layout file that predates the key. Test:
      `view_menu_readable_width_centers_notes_and_persists` and the layout round-trip.
- [x] Full-width mode keeps the current padding and caret/scrolling behavior. X11:
      `sic-m9-005-full-width.png`; the checkbox click test still passes in readable mode.
- [x] `./scripts/check.sh` passes and X11 evidence records the revealed markers and both
      widths.

## Verification

```
nix develop -c cargo test -p app-ui
# The vendored crate is outside the workspace; test a copy so Cargo does not
# reject the path package.
cp -r vendor/zorite-editor /tmp/opencode/zorite-test
nix develop -c cargo test --manifest-path /tmp/opencode/zorite-test/Cargo.toml
SIC_CONFIG_DIR=/tmp/opencode/sic-m9-005-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m9-005-vault
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: cut after M9-004. The vendored zorite source and the uncommitted
  M9/M14 working tree were present on `main`; committed as the baseline before starting
  this task.
- 2026-12-11 agent: implemented. `Style::always_hide` is `formatting` in the vendored
  scanner and `hidden_runs` reveals formatting markers with the caret's construct while
  a selection still shows the rendered form; `fmt_delete_range` skips only markers the
  last paint left hidden, so a revealed marker deletes like text. `Layout` gained
  `readable_width` (default on, persisted as `readable_width=0/1`) and the View menu
  gained "Readable line width". Live/Source and Reading share a 42rem centered column
  with `px_8`, or keep the old full-width `px_3` layout when off.
- 2026-12-11 verification: `cargo test -p app-ui` 277 passed; the vendored crate is
  outside the workspace, so its tests ran from a copy at `/tmp/opencode/zorite-test`
  with `cargo test --manifest-path` (85 passed). X11 on `:137` against
  `/tmp/opencode/sic-m9-005-vault` with fresh config and state directories: `**hi**`
  showed its markers with the caret between `h`/`i`, hid them at the line end, and
  Backspace at the closing marker removed one `*` instead of the body. The View menu
  showed "Readable line width" checked; turning it off wrote `readable_width=0` and
  let the text use the full pane; turning it back on centered Live, Source and Reading
  in the 672px column. Screenshots: `/tmp/opencode/sic-m9-005-reveal.png`,
  `sic-m9-005-rendered.png`, `sic-m9-005-marker-delete.png`,
  `sic-m9-005-view-menu.png`, `sic-m9-005-source-centered.png`,
  `sic-m9-005-reading-centered.png`, `sic-m9-005-full-width.png`.
  `./scripts/check.sh` passed (format, clippy, nextest, doctests, machete, deny, audit,
  task board, dependency policy).

## Result

Done. The caret's formatting construct now reveals its Markdown (`**`, `*`, `~~`, inline
code, `<u>`, `<mark>`) in the vendored zorite scanner, and hides again when the caret
leaves it; a selection still shows the rendered form. `fmt_delete_range` skips only
markers the last paint left hidden, so Backspace on a revealed marker removes the marker
itself instead of the adjacent body character. `Layout` gained `readable_width` (default
on, persisted in the layout file), surfaced as View → Readable line width. Live, Source
and Reading share the 42rem centered column with `px_8`; with the option off they keep
the previous full-width `px_3` layout. Toggling re-wraps the buffer and brings the active
caret back into view.

Verification: `cargo test -p app-ui` 277 passed; the vendored crate's tests ran from a
copy outside the workspace and passed 85; `./scripts/check.sh` green. X11 on a private
Xephyr display (`:137`) recorded the revealed/hidden markers, the delete behavior, the
checked View item, and readable/full-width Live, Source and Reading
(`/tmp/opencode/sic-m9-005-*.png`, listed in the log). D-0044 and
`vendor/zorite-editor/PATCH.md` list the third vendor delta. No additional decision.

Known limits: the vendored crate is not a workspace member, so its unit tests run from
a copy; zorite still exposes no accesskit text node (M9-004's documented limit).
