---
id: M3-003
title: Toggle task completion
phase: M3
status: doing
depends_on: [M3-002]
branch: task/M3-003-toggle-task
---

## Goal

Make the Tasks pane round-trip a checkbox: pressing Space on the selected task flips its
state in the source note, changing only the byte inside the checkbox and saving through
the atomic vault path. Everything else — list marker, title, metadata, line endings —
stays byte-identical, so an open task toggled done and back restores the original file.

## Context

- Stack §7: reads Obsidian Tasks syntax, writes one canonical checkbox format.
- D-0014 (task model and limits), D-0015 (throwaway view index), M3-002 (task list).
- `app-core::task::parse` already returns absolute source offsets and `Vault::write_note`
  is the only write path; the editor's unsaved-buffer guard must keep working.

## Scope

In:

- `app-core::task`: expose the checkbox state byte on `Task` and a pure `set_status`
  that replaces only that byte (canonical `x` for done), leaving the rest of the note
  untouched.
- `app-ui`: Space on the selected task toggles open ↔ done; cancelled becomes open.
  Re-read the note, verify the row still matches the task at that offset, then write
  with `Vault::write_note`.
- A clean open note is updated in place (editor, text and hash) so it stays clean; an
  unsaved buffer on that note refuses the toggle with an explanation.
- A stale row (note edited on disk) or an I/O failure writes nothing, explains in the
  Tasks pane, and refreshes the list when the row no longer matches.
- Tests: byte-exact core round-trip, toggling an open and a closed note, dirty refusal,
  stale row.
- Update the task board.

Out:

- Clicking the checkbox, quick capture, metadata editing or writes by the agenda.
- Undo integration, batch toggles, persistent index sharing.
- Recurrence, done dates or other new task syntax.

## Acceptance criteria

- [ ] Space flips the selected task on disk and changes only the checkbox state byte.
- [ ] An open task (`[ ]`) toggled done and back restores the exact original bytes.
- [ ] A clean open note reflects the toggle without becoming dirty; a dirty buffer
      refuses with a visible message.
- [ ] A stale row or write failure writes nothing and explains itself.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core task
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m3-003-config nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m3-003-vault
nix develop -c ./scripts/check.sh
```

Record fixture tasks and exact note bytes before and after toggling, the refresh order,
the dirty refusal, the stale-row refusal and the desktop launch result in the log.

## Log

- 2026-11-25 agent: cut from the M3-002 Result follow-up; started on branch
  `task/M3-003-toggle-task`.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
