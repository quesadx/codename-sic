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
