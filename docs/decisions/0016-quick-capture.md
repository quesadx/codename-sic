# D-0016: Quick capture target and format

- Status: accepted
- Date: 2026-11-25
- Task: M3-004

## Context

M3 has parsed, listed and toggled Markdown tasks, but there is no way to add one from the
app without opening a note and typing the checkbox syntax. Daily notes and a configurable
capture location do not exist yet; settings only hold the vault and theme. Capture must
still go through `Vault::write_note` and must never clobber an unsaved buffer.

## Decision

`tasks::QuickCapture` (`ctrl-n` by default, configurable through `keymap.json`, also in
the command palette) opens the existing command palette as a one-line prompt. Enter
appends one open task to `Inbox.md` at the vault root, creating the note when missing.
Escape and an empty title write nothing.

`app-core::task::append_capture` builds the bytes: `- [ ] <title>` using the note's
existing CRLF ending when it already ends with one, otherwise `\n`. Existing bytes are
preserved; a title with newlines is joined into one line. Metadata typed in the prompt
(Obsidian Tasks dates, priorities, `project:`/`repo:`/`follow-up:`) stays in the line and
the normal parser indexes it on the next task query. A capture is refused, with the prompt
kept open, when the open `Inbox.md` buffer is dirty, when the note changed between the
append read and the write, or when the read/write fails.

## Consequences

Quick capture works without daily-note or settings work and the captured task appears in
the Tasks pane, CLI index and future agenda through the same parser. The target is fixed
at `Inbox.md` for now; upgrade when settings gain a capture path or daily notes. A capture
is one line, so multi-line bodies and structured metadata prompts remain out of scope. The
`app-cli` can reuse `append_capture` when its capture command is scheduled.
