# sic patches: zorite-editor 0.11.13

`vendor/zorite-editor` is the MIT-licensed crates.io source of `zorite-editor`
0.11.13 (`git diff --no-index` against the registry copy shows the whole delta).

Deltas:

- **Grip.** `src/lib.rs`: `grip_visible: bool` (default `true`),
  `set_grip_visible`, `grip_visible()`, and the grip-hover bail.
  `src/element.rs`: skip the grip paint/hitbox and the window-level hover
  listener when `grip_visible` is false. sic calls `set_grip_visible(false)`
  when it creates a note editor (`app-ui/src/shell/mod.rs`); the keyboard
  move-lines actions still work.
- **Caret blink.** `src/lib.rs`: 500 ms visible/hidden phases while focused,
  reset to visible on every edit or caret move, stopped on blur (also from
  `src/element.rs`'s paint gate). Upstream 0.11.13 paints a steady caret.
- **Tag clicks.** `src/lib.rs`: a left-click on a `#tag` (which `zorite-markdown`'s
  `links` reports as `LinkHit::Page("tag")`) emits `OpenWikiLink("#tag")`, so the host
  can tell a tag from a `[[note]]` click and open a search instead of a note.
- **Formatting marker reveal.** `src/markdown_syntax.rs`: the `Style::always_hide`
  flag is now `formatting`, and `hidden_runs` no longer exempts formatting markers
  from the caret's construct reveal, so `**`, `*`, `~~`, `` ` ``, `<u>` and `<mark>`
  show while the caret is inside the construct and hide again outside it.
  `src/lib.rs`'s `fmt_delete_range` skips only markers the last paint left hidden,
  so backspace on a revealed marker removes the marker itself, not the body.
- **Math hooks (D-0060).** `src/lib.rs`: `EditorEvent::InsertMath`, emitted by a new
  right-click row "Insert math block" under "Turn into" (`Labels::insert_math_block`,
  `insert_math_from_menu`; hovering the row closes the Turn-into flyout);
  `EditorEvent::EditMath` gains `pointer: bool`, true only for the inline-formula click,
  the block click and `edit_math_at_caret`; `EditorEvent::MathMenu` gains the block's
  `range`. Test: `tests::math_events_carry_pointer_and_insert`.

- **Event reference hook (M40-001).** `src/lib.rs`: `EditorEvent::InsertEvent`, emitted by
  a right-click row "Insert event reference" under "Insert math block"
  (`Labels::insert_event`, `insert_event_from_menu`). Covered by the same test,
  `tests::math_events_carry_pointer_and_insert`.

Updating to a new zorite version: copy the new registry source over this
directory, bump the exact pin in `app-ui/Cargo.toml` to match, re-apply every
delta above, then run `./scripts/check.sh`. The vendored crate is not a workspace
member, so its own tests run from a copy with an empty `[workspace]` table appended to
its `Cargo.toml` and the workspace `Cargo.lock` beside it. Remove this vendor directory and
the `[patch.crates-io]` entry in the workspace `Cargo.toml` when upstream covers
all of them:
https://github.com/packetThrower/zorite-editor
- **Large-note frames (M51-001).** Three changes that cut a 1 MB note's frame by about a
  quarter (instructions -30%), none altering what is painted:
  `src/element.rs` `prepaint` builds link hitboxes only for rows within a viewport of the
  visible area (two binary searches on `line_tops`), not for every row of the document;
  `src/lib.rs` `ShapedDoc::push_offscreen` pushes `WrappedLine::default()` for a
  windowed-out row instead of shaping an empty string, and `shape_document`'s band skip
  uses it; `shape_document` reads the cached `scan.math` instead of re-parsing math
  regions each call. `src/lib.rs` also adds `EditorState::content_generation()` (the
  existing `content_gen`) so the host can skip per-frame scans of an unchanged buffer.
  Re-apply all four on a zorite bump.
- **Per-row memory (M51-002).** `src/element.rs` / `src/lib.rs`: `ShapedDoc::with_capacity`
  reserves every per-row vector at the line count instead of doubling; `tables`,
  `widgets` (and the editor's saved `table_rows`) and `rtl` hold `Option<Box<..>>` so a plain
  row pays 8 bytes instead of 152, 104 and 112. Sites read them with `Option::as_deref`;
  `push` boxes. Re-apply with the other deltas on a zorite bump.

- **Shaping reuse across frames (M52-002).** `src/element.rs`: `shape_for` / `shape_with` replace
  the two `shape_document` call sites (measure and prepaint). A frame whose `DocKey`
  (`src/lib.rs`: content generation, wrap width, caret row, selection, font size, scale,
  run epoch, text colour, tab indent, math em, shaping band, link hover, diagnostic style,
  folded headings) equals the last shaping's, and whose recorded image and math provider
  calls (image, math, chip, embed, mermaid, code highlight) return the same results, reuses it.
  Documents under 400 rows, a resize drag or a block edit, or a right-to-left row opt out. `src/lib.rs`: `ShapeCaches::doc` (cleared by
  `set_diagnostics`, `set_markdown_style`, `restyle_hovered_link` and every provider
  setter), `ShapedDoc::wrapped` and `EditorState::wrapped` become `Rc<Vec<WrappedLine>>`
  (`WrappedLine` is not `Clone`), `PackedDoc` keeps the per-row slots sparsely, and
  `EditorState::shape_reuse_count()` is public for tests and probes. The block image and
  math providers are stored as `Rc` so a frame can wrap them with a recorder. Re-apply
  with the other deltas on a zorite bump.
- **Typing path (M52-003).** `src/lib.rs`: `scan_data` skips the table, mermaid, math,
  property and alert-fold passes unless the note contains their trigger text (`|`,
  `mermaid`, `$$`, `::`, `[!`; each pass's output requires it), `line_starts` uses
  `match_indices` (memchr) instead of a byte filter, `ScanData::starts` and
  `lines_from_starts` replace the two `split('\n')` passes over the whole text, and
  `FastHasher` (fixed-key multiply-rotate with an avalanche) replaces `DefaultHasher` and
  SipHash in the per-row cache keys and the three `u64`-keyed maps. `src/element.rs`:
  `shape_document` builds its lines from `scan.starts`; the hasher swap touches every
  `DefaultHasher::new()` site. Re-apply with the other deltas on a zorite bump.
- **First-frame memory (M61-009).** A 1 MB note held about 90 MB at its first frame's peak because the
  first shaping (no shaping band published yet) kept every row's shaped line, run cache entry and layout, and
  glibc never gives such a peak back. `src/lib.rs`: `Lines` replaces `Vec<WrappedLine>` for
  `ShapedDoc::wrapped`, `EditorState::wrapped` and `PackedDoc::wrapped`: a windowed-out row is `None` and
  reads back as one shared empty `WrappedLine` (each `WrappedLine::default()` allocated two `Arc`s, about 160
  bytes); `ShapedDoc::provisional` / `PackedDoc::provisional` carry the band a provisional shaping assumed.
  `src/element.rs` `shape_document`: with no band, a markdown note of 400+ rows assumes one at the top (two
  viewports); a plain row below it is measured and its shaped line, run cache entry and display map are
  dropped at once (`transient`), and a plain ASCII row whose bytes at 1.2 em fit the wrap width is measured
  without shaping (`push_offscreen(h, mark, 1)`); heights and wrap rows are cached as before, so every row
  top is exact. `prepaint` calls `window.request_animation_frame()` when the real viewport reaches past a
  provisional band. Tests: `app-ui` `shell::tests::shape_reuse::the_first_frame_of_a_large_note_measures_every_row`.
  Re-apply with the other deltas on a zorite bump.
