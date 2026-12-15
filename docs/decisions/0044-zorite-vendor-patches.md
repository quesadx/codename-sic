# D-0044: Vendor zorite-editor for the grip, caret and reveal patches

- Status: accepted
- Date: 2026-12-11
- Amends: D-0035

## Context

D-0035 adopted `zorite-editor 0.11.13` for Live mode with "no forked or patched
crate" as a spike gate. In Live mode, hovering a line paints a six-dot
block-drag grip 22 px left of the editor; 0.11.13 exposes only
`set_grip_inset` (which moves it), not a way to hide it. sic does not use
drag-reorder, and the grip reads as stray chrome in the page gutter.

The same release paints a steady caret whenever the editor has focus; it has no
blink timer, so the text cursor never blinks.

A swap was checked: `gpui-kit-markdown-editor 0.6.0` is the same size and uses
the pinned `gpui-kit`, but it is a GFM block editor without wiki-links, tags,
math, mermaid, callouts/properties, or zorite's raw Source mode. Replacing the
editor would regress v1 note scope to remove a cosmetic handle.

## Decision

Vendor the MIT `zorite-editor 0.11.13` source in `vendor/zorite-editor` and
select it with `[patch.crates-io]` in the workspace `Cargo.toml`. The deltas
are:

- a `grip_visible` flag (default `true`), `set_grip_visible`, and gates on the
  grip paint, hitbox and hover listener in `element.rs`. sic calls
  `set_grip_visible(false)` when it creates a note editor; the move-lines
  keyboard actions still work;
- a 500 ms caret blink in `EditorState`, reset to visible on every edit or
  caret move and stopped on blur (with the paint gate in `element.rs`);
- a formatting-marker reveal: `**`, `*`, `~~`, `` ` ``, `<u>` and `<mark>` are
  ordinary markers now, so the caret's construct shows its raw source like links
  and headings do. Upstream's Cditor-style rule kept them hidden even under the
  caret, which left no keyboard path to remove the markers. The scanner keeps a
  `formatting` flag for pair detection, and `fmt_delete_range` skips only markers
  the last paint left hidden.

Storage and host providers are untouched.

## Consequences

A dependency is now vendored, so D-0035's no-patch gate no longer holds for
this release. Future zorite upgrades must re-apply the three small deltas (see
`vendor/zorite-editor/PATCH.md`) or drop them once upstream ships equivalents.
The vendored source still goes through `cargo deny`, clippy and the licence
checks like the registry copy.

## Update 2026-12-14 (M29-004)

A fourth patch: a left-click on a `#tag` emits `OpenWikiLink("#tag")` instead of
`OpenWikiLink("tag")`, so ksic can open a tag search and no longer creates `tag.md`.
Recorded in `vendor/zorite-editor/PATCH.md`; drop it when upstream distinguishes tag
clicks.

## Update 2026-12-15 (M33-001)

A fifth patch for math editing (D-0060): an `InsertMath` event from a right-click row,
`pointer` on `EditMath` and the block `range` on `MathMenu`. Recorded in
`vendor/zorite-editor/PATCH.md`.
