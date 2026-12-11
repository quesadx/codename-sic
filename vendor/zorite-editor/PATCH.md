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

Updating to a new zorite version: copy the new registry source over this
directory, bump the exact pin in `app-ui/Cargo.toml` to match, re-apply both
deltas, then run `./scripts/check.sh`. Remove this vendor directory and the
`[patch.crates-io]` entry in the workspace `Cargo.toml` when upstream covers
both:
https://github.com/packetThrower/zorite-editor
