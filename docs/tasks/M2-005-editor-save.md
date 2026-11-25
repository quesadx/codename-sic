---
id: M2-005
title: Editor, dirty state and atomic save
phase: M2
status: done
depends_on: [M2-004, M1-002]
branch: "task/M2-005-editor-save"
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

- [x] Loading, editing and `ctrl-s` on a fixture note writes the exact edited bytes.
- [x] Dirty state is visible and clears only on a successful save.
- [x] A file changed on disk is never overwritten by an unaware save; the user is told
      and can reload or discard.
- [x] Switching notes cannot silently drop unsaved text.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-25 agent: branch `task/M2-005-editor-save`; started.
- 2026-11-25 agent: the read-only `TextView` is replaced by
  `gpui_component::input::Textarea` over a `TextareaState` created with the note text
  when the read completes. `NoteBody::Loaded` now carries the editor entity; a
  `Subscribe`d `InputEvent::Change` re-renders the shell, and dirty is derived by
  comparing the live buffer with the loaded text (so reverting an edit clears it).
  `ctrl-s` re-reads the file, refuses the write when the blake3 hash differs from the
  loaded one, and otherwise calls `Vault::write_note`, replacing the stored text and
  hash. A refused save shows `File changed on disk` with `Reload` (take disk bytes) and
  `Overwrite` (explicitly save the buffer). Save errors keep the buffer and dirty flag
  and show the `VaultError` text in the header.
- 2026-11-25 agent: switch rule chosen: **block**. `Shell::select` refuses any selection
  change while dirty (`Unsaved changes: save with ctrl-s before switching.`), so
  keys, clicks and the palette cannot drop text. The palette's reload command is blocked
  the same way. `Enter` on the sidebar hands focus to the editor; while the editor is
  focused the arrows, Enter and Escape stay with the input.
- 2026-11-25 agent: `cargo test -p app-ui` passes 18/18. New coverage:
  `editing_then_ctrl_s_writes_the_exact_buffer` (type `!`, dirty marker + status
  `unsaved`, ctrl-s, file is `# Alpha\n\n- one\n- two!` byte-for-byte, dirty clears,
  stored `NoteContent` equals `Vault::read_note`),
  `external_change_refuses_save_and_reload_takes_the_disk_version` (disk changed to
  `changed elsewhere\n`; ctrl-s leaves it untouched, conflict banner + buffer kept;
  Reload swaps in `changed elsewhere\n` and clears dirty),
  `explicit_overwrite_replaces_the_newer_disk_version` (Overwrite writes the buffer),
  `switching_with_unsaved_text_is_refused_until_saved` (click a row: selection stays,
  message shown; ctrl-s then the click switches to `folder/beta.md`), and
  `failed_save_keeps_the_buffer_and_dirty_state` (vault dir mode `0555`: inline
  `failed to write note ...`, buffer and dirty kept; after `0755` the retry saves).
- 2026-11-25 agent: X11 run against `/tmp/sic-fixture` (alpha.md = heading, a paragraph
  with bold/link, checklist and numbered list; beta.md in `folder/`). `Enter` focused
  the editor (no working pointer warps on this host, so the keyboard path was used),
  `ctrl+End` + typing ` EDITED` showed the blue `● unsaved — ctrl-s to save` line and
  the status bar `sic-fixture · 2 notes · 23 words · 139 chars · unsaved`, and `ctrl+s`
  wrote `...2. second step\n EDITED` to disk and cleared both markers. After
  `printf 'EXTERNAL CHANGE\n' > alpha.md`, typing `!` and `ctrl+s` left the disk file
  untouched and showed `File changed on disk  Reload  Overwrite`, buffer and
  `· unsaved` intact. `ctrl+p` → `beta` → `Enter` left `alpha.md` selected with
  `Unsaved changes: save with ctrl-s before switching.`. Screenshots:
  `/tmp/sic-m2-005-initial.png`, `/tmp/sic-m2-005-dirty.png`,
  `/tmp/sic-m2-005-saved.png`, `/tmp/sic-m2-005-conflict.png`,
  `/tmp/sic-m2-005-switch-blocked.png`.
- 2026-11-25 agent: `./scripts/check.sh` passes (fmt, clippy, nextest, doctests,
  machete, deny, audit, dependency policy).

## Result

The content pane is now the editor: a `Textarea` over the selected note, with the path
header, dirty marker (`● unsaved — ctrl-s to save`) and a status-bar `· unsaved` suffix.
`ctrl-s` saves through `Vault::write_note`, updating the stored text + blake3 hash so
dirty clears only after a successful write; failures keep buffer, dirty flag and show the
error inline. Saves re-read the file first and, when its hash differs, refuse and offer
`Reload` (disk wins) or `Overwrite` (buffer wins), never a silent clobber. The switch rule
is block: any selection change while dirty is refused with a message, across keys, clicks
and the palette. `Enter` on the sidebar focuses the editor. Follow-ups: none new;
M2-006/M2-007 (live preview) and M2-008 (settings/keymap) build on this editor.
