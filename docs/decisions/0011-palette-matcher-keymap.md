# D-0011: Palette matcher, licence exception and default keymap

- Status: accepted
- Date: 2026-11-25
- Task: M2-003

## Context

The quick switcher needs to rank vault-relative note paths by fuzzy match, not by
case-insensitive substring as `gpui-component`'s `Command` does locally. Stack §5 names
`nucleo-matcher` for exactly this. It is MPL-2.0; D-0004 only admitted three unmodified
MPL-2.0 crates pulled by GPUI, so a new dependency needs its own record.

The app also needs placeholder-free defaults before M2-008 adds user keymaps: opening the
note switcher, opening the command palette, closing either overlay, and the initial
command set.

## Decision

Add `nucleo-matcher` 0.3.1 to `app-ui` only. It is used unmodified, with its default
features, to score paths through `Pattern::parse(..., CaseMatching::Smart,
Normalization::Smart)` and `Config::DEFAULT.match_paths()`. Results sort by score
descending and path ascending, so ranking is deterministic. `deny.toml` gains an
MPL-2.0 exception for this one version, in the same spirit as D-0004.

Reuse `gpui_component::command` for the overlay input, list, selection and scrolling.
Note mode runs it with `filterable(false)` because the host supplies the ranked entries
through `on_query`; command mode keeps its local substring filter over three fixed
commands: reload notes, switch to note mode, quit.

Default keys, hard-coded until M2-008:

| Key | Action |
|---|---|
| `ctrl-p` | note switcher (fuzzy path ranking) |
| `ctrl-shift-p` | command palette |
| `up` / `down` | move the highlighted row |
| `enter` | select the note / run the command |
| `escape` | close the overlay, including with a non-empty query |

`gpui-component` binds Escape in its `Command` context to clear the query before
cancelling. `app-ui` registers `DismissPalette` in the same context afterwards, so the
later binding wins at equal precedence and Escape closes on the first press. The binding
is registered once by `app-ui`'s `shell::init`, after `gpui_kit::init`.

## Consequences

The palette is synchronous and reads the note list already open in the shell; it does not
touch the SQLite index or FTS. Reload re-walks the vault through `Vault::list_notes` and
preserves the selected path when it still exists. When M2-008 lands, these keys move into
the user keymap and the command list and ranking stay as they are. Revisit the
`nucleo-matcher` licence exception only if the crate changes or is replaced; a future
search palette can reuse the same dependency.
