---
id: M3-003
title: Toggle task completion
phase: M3
status: done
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

- [x] Space flips the selected task on disk and changes only the checkbox state byte.
- [x] An open task (`[ ]`) toggled done and back restores the exact original bytes.
- [x] A clean open note reflects the toggle without becoming dirty; a dirty buffer
      refuses with a visible message.
- [x] A stale row or write failure writes nothing and explains itself.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-25 agent: `Task` now carries the single state byte (`state_range`), and
  `Task::set_status` rebuilds the note text with only that byte replaced (canonical `x`
  for done). The new CRLF test exposed an M3-001 bug: a trailing `\r` made the trailing
  metadata parser fail, so metadata stayed in the title. `parse_content` now trims the
  trailing spaces/tabs/`\r` before reading fields; ranges stay absolute and valid.
- 2026-11-25 agent: the Tasks pane handles Space: it re-reads the note, requires the
  same source start and title as the indexed row, flips todo ⇄ done (cancelled becomes
  todo), writes with `Vault::write_note`, updates a clean open note's editor/text/hash
  in place, and re-queries the pane. A dirty open note is refused with
  `Unsaved changes: save before toggling tasks.`; a stale row shows
  `Task changed on disk; tasks refreshed.` and never writes. Messages render above the
  list and clear on the next successful toggle or pane open.
- 2026-11-25 agent: `cargo test -p app-core task` passes 15/15; `cargo test -p app-ui`
  passes 36/36. New tests: byte-exact toggle and round-trip with CRLF and metadata,
  state normalization and stale ranges, toggling a closed note and back, the open note
  staying clean with a matching hash, the dirty refusal, and a stale row refreshing.
- 2026-11-25 agent: `nix develop -c ./scripts/check.sh` passes fmt, clippy, nextest
  (125 passed, 1 skipped), doctests, machete, deny, audit, task board and dependency
  policy. Audit reports the existing nine allowed unmaintained-crate warnings and no
  vulnerabilities.
- 2026-11-25 agent: X11 run (`env -u WAYLAND_DISPLAY`) against
  `/tmp/opencode/sic-m3-003-vault` with `alpha.md` (two open tasks, one done, with due
  dates/priority/project) and `folder/beta.md` (open task with scheduled/repo/follow-up).
  `ctrl-t` showed four rows open-first. Space on `alpha task` wrote `[x]` and moved it to
  the done group; End + Space restored the exact original bytes (SHA-256 `694755e5…`).
  Space on `beta task` changed only `folder/beta.md` (`100f8ac8…` → `d8d4b6e2…`, alpha
  unchanged) and Space again restored `100f8ac8…`. Typing ` EDITED` in the editor then
  Space in Tasks left the disk hash `694755e5…` and showed the unsaved refusal. Saving,
  rewriting `alpha.md` to `changed outside\n`, then Space left that file untouched,
  showed `Task changed on disk; tasks refreshed.` and the pane refreshed to beta's task.
  Screenshots: `/tmp/opencode/sic-m3-003-notes.png`, `-tasks3.png`, `-toggled.png`,
  `-roundtrip.png`, `-beta-toggled.png`, `-beta-restored.png`, `-dirty-refusal.png`,
  `-stale.png`; log `/tmp/opencode/sic-m3-003-x11.log`. A Wayland run stayed alive for
  the 10-second timeout with only the known font/Vulkan warnings
  (`/tmp/opencode/sic-m3-003-wayland.log`).

## Result

The Tasks pane now round-trips checkboxes. `Task::set_status` rewrites only the state
byte, so list markers, titles, metadata and line endings stay byte-identical; an open
task toggled done and back restores the original file hash. `app-ui` binds Space to the
selected row, re-reads the note, verifies the indexed start and title still match, then
writes through `Vault::write_note`. A clean open note is updated in place and stays
clean; an unsaved buffer refuses the toggle; stale rows and write errors write nothing
and explain themselves above the list. Follow-ups: quick capture and the agenda remain
per the plan; a clickable checkbox and metadata editing are still out of scope.
