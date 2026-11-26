---
id: M3-004
title: Quick capture a task
phase: M3
status: doing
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

- [ ] `ctrl-n`, Enter appends `- [ ] <title>` to `Inbox.md`; a second capture appends
      after the first and existing bytes stay byte-identical.
- [ ] A missing `Inbox.md` is created with just the captured line; `Inbox.md` appears in
      the Notes list.
- [ ] An empty title or Escape writes nothing.
- [ ] A dirty open `Inbox.md` refuses with a visible message, keeps the typed title, and
      changes no bytes; a clean open `Inbox.md` stays clean after capture.
- [ ] The Tasks pane shows the captured task on its next refresh; `./scripts/check.sh`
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

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
