---
id: M3-004
title: Quick capture a task
phase: M3
status: done
depends_on: [M3-003]
branch: task/M3-004-quick-capture
---

## Goal

Capture a task without leaving the current note: a configurable key opens a one-line
prompt, and Enter appends one canonical open checkbox line to `Inbox.md` at the vault
root. The capture note is created when missing, existing bytes and line endings are
preserved, and an open `Inbox.md` with unsaved text refuses the append instead of
clobbering the buffer.

## Context

- Stack §7: tasks are Markdown checkbox lines; the app writes one canonical format.
- D-0014 (task model), D-0015 (task view reads a throwaway index), M3-003 (round-trip).
- `app-core::task` already parses and formats the checkbox state; `Vault::write_note` is
  the only write path. Reuse the existing palette and dirty-buffer guard.

## Scope

In:

- `app-core::task`: a pure `append_capture` that appends `- [ ] <title>\n` to a note's
  text, preserving every existing byte and the note's LF/CRLF line ending; empty or
  whitespace-only titles produce no line.
- `app-ui`: `tasks::QuickCapture` opens a capture palette (`ctrl-n` default,
  configurable), also reachable from the command palette. Enter appends, Escape cancels.
- A missing `Inbox.md` is created; the note list picks it up without a reload. Capture
  refreshes the Tasks pane when visible and updates a clean open `Inbox.md` editor and
  hash in place so it stays clean.
- A dirty open `Inbox.md`, a read failure or a write failure writes nothing, shows the
  reason in the prompt, and keeps the typed title.
- Tests: append/round-trip of the captured line, create and append twice, empty input,
  dirty refusal, clean open-note update, tasks-pane refresh.
- Update the task board, README keymap example, D-0013 action table and a capture
  decision record.

Out:

- CLI capture, daily notes, configurable capture path, metadata prompts or a task editor.
- Clicking checkboxes, VTODO mapping, the agenda, sync or file watching.
- Changing the parser, index schema or note search.

## Acceptance criteria

- [x] `ctrl-n`, Enter appends `- [ ] <title>` to `Inbox.md`; a second capture appends
      after the first and existing bytes stay byte-identical.
- [x] A missing `Inbox.md` is created with just the captured line; `Inbox.md` appears in
      the Notes list.
- [x] An empty title or Escape writes nothing.
- [x] A dirty open `Inbox.md` refuses with a visible message, keeps the typed title, and
      changes no bytes; a clean open `Inbox.md` stays clean after capture.
- [x] The Tasks pane shows the captured task on its next refresh; `./scripts/check.sh`
      passes.

## Verification

```
nix develop -c cargo test -p app-core task
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m3-004-config nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m3-004-vault
nix develop -c ./scripts/check.sh
```

Record the fixture, exact `Inbox.md` bytes after two captures, empty and Escape results,
the dirty refusal, the clean open-note update, the Tasks pane refresh and the desktop
launch result in the log.

## Log

- 2026-11-25 agent: cut from the PLAN order after M3-003 (quick capture, then VTODO and
  the agenda); started on branch `task/M3-004-quick-capture`.
- 2026-11-25 agent: added `app_core::task::append_capture`. It preserves existing bytes,
  uses CRLF when the note already does, joins whitespace/newlines into one title and
  writes `- [ ] <title>`; empty titles return `None`. `tasks::QuickCapture` (`ctrl-n`,
  configurable, plus a command-palette entry) opens the existing palette as a one-line
  prompt. Enter reads the prompt's current query, refuses a dirty open `Inbox.md`, guards
  the append against a concurrent disk change, writes with `Vault::write_note`, inserts
  `Inbox.md` into the note list without moving the current selection, updates a clean open
  editor and hash, and refreshes the Tasks pane. Failures keep the prompt open with the
  title and a message. D-0016 records the target/format choice.
- 2026-11-25 agent: `cargo test -p app-core task` passes 17/17 and `cargo test -p app-ui`
  passes 39/39. New tests cover byte/CRLF-preserving appends, captured lines parsing as
  tasks, create + two ordered captures, Escape/empty no-write, dirty refusal with the
  prompt kept, clean open-note update, task-pane refresh, selection staying on the open
  note, and the command-palette entry.
- 2026-11-25 agent: `nix develop -c ./scripts/check.sh` passes fmt, clippy, nextest
  (130 passed, 1 skipped), doctests, machete, deny, audit, task board and dependency
  policy. Audit reports the existing nine allowed unmaintained-crate warnings and no
  vulnerabilities.
- 2026-11-25 agent: X11 run (`env -u WAYLAND_DISPLAY`) against
  `/tmp/opencode/sic-m3-004-vault` (`alpha.md` with one due task, `folder/beta.md`).
  `ctrl-n` showed `Capture a task in Inbox.md`; typing `capture from desktop` and Enter
  created `Inbox.md` with exactly `- [ ] capture from desktop\n`, listed it first and kept
  alpha open. A second capture appended `- [ ] second capture due 2026-12-03`;
  `ctrl-t` showed four tasks including both captures. Editing the open Inbox buffer then
  capturing `should not write` left the file at SHA-256 `e5cecc74…` and showed
  `Unsaved changes: save before capturing.` with the prompt and title kept. After saving,
  capturing `after save edit` appended to the open editor without dirtying it. A fresh
  vault (`alpha.md` selected, no Inbox) gained `Inbox.md` while the selection and open
  note stayed on alpha. Screenshots: `/tmp/opencode/sic-m3-004-prompt.png`, `-typed.png`,
  `-captured.png`, `-tasks.png`, `-dirty-refusal.png`, `-clean-update.png`,
  `-selection.png`; log `/tmp/opencode/sic-m3-004-x11.log`. A Wayland run stayed alive
  for the 10-second timeout with only the known font/Vulkan warnings
  (`/tmp/opencode/sic-m3-004-wayland.log`).

## Result

Quick capture now appends a canonical task to `Inbox.md` from the app. `ctrl-n` opens a
one-line prompt (also in the command palette); Enter creates or appends to the capture
note through the atomic vault path, preserving existing bytes and line endings. A dirty
open Inbox refuses without losing the typed title or writing bytes; a clean open Inbox is
updated in place and stays clean. The Notes list and a visible Tasks pane refresh
immediately, and the selection stays on the open note. Follow-ups: VTODO mapping and the
agenda remain per the plan; a configurable capture note or daily notes can replace the
fixed `Inbox.md` when settings grow (D-0016).
