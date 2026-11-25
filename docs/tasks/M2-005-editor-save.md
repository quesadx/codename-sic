---
id: M2-005
title: Editor, dirty state and atomic save
phase: M2
status: todo
depends_on: [M2-004, M1-002]
branch: ""
---

## Goal

Edit a real vault note in the app and save it without data loss. This is the M2 exit
demo: load, change, explicitly save, and refuse to clobber a file that changed underneath.

## Context

- Stack §4 (`gpui-component` editor for raw Markdown), §12 (UI tests).
- `Vault::write_note` is the atomic path (same-directory temp, fsync, rename); `read_note`
  returns the exact-bytes hash for conflict checks. D-0006.
- `gpui_component::input::{Textarea, InputState}` is the multiline editing surface.

## Scope

In:

- Replace the read-only body with a multiline editor bound to the selected note; keep the
  path header and reading metadata.
- Dirty state: changed buffer marks the note dirty in the header/sidebar and status bar.
- `ctrl-s` saves through `Vault::write_note`; success clears dirty and updates the stored
  hash; failure shows the error and keeps the buffer and dirty flag.
- External-change guard: re-read the file before writing; if the on-disk hash differs from
  the loaded hash, refuse the save, keep the user's buffer, and offer reload/discard. No
  silent overwrite and no conflict copy yet.
- Switching notes with unsaved changes asks for confirmation (save/discard/cancel) or
  blocks the switch; pick one, implement it, and document it.
- Tests with a temp vault: edit/save round-trip is byte-exact, dirty clears on save,
  failed save keeps state, external change is refused, and switch-with-dirty follows the
  chosen rule. Headless UI coverage for the save keybinding.

Out:

- Autosave, live preview (M2-006/M2-007), multi-cursor/undo customization, conflict
  copies, file watching.

## Acceptance criteria

- [ ] Loading, editing and `ctrl-s` on a fixture note writes the exact edited bytes.
- [ ] Dirty state is visible and clears only on a successful save.
- [ ] A file changed on disk is never overwritten by an unaware save; the user is told
      and can reload or discard.
- [ ] Switching notes cannot silently drop unsaved text.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the edited note bytes, the dirty indicator, the save key, and the external-change
refusal in the log. This is the M2 gate demo; M2-007/M2-008 add preview and settings.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
