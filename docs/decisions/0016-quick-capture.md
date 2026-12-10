# D-0016: Quick capture target and format

- Status: accepted; capture target amended by M10-005 (D-0037 removed metadata)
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
appends one open task to the target note, creating it when missing; the prompt names the
target. Escape and an empty title write nothing.

The target since M10-005: the open folder project's `Inbox.md`, else the active note's
project inbox (or a legacy project note itself), else `Inbox.md` at the vault root. A
project page open in the content pane wins over the active note. Folder membership comes
from the project list when loaded and from the `_project.md` ancestors otherwise.

`app-core::task::append_capture` builds the bytes: `- [ ] <title>` using the note's
existing CRLF ending when it already ends with one, otherwise `\n`. Existing bytes are
preserved; a title with newlines is joined into one line. Metadata typed in the prompt
(Obsidian Tasks dates and priorities) stays in the line and the normal parser indexes it
on the next task query; old `project:`/`repo:`/`follow-up:` tokens are stripped by D-0037. A capture is refused, with the prompt
kept open, when the open `Inbox.md` buffer is dirty, when the note changed between the
append read and the write, or when the read/write fails.

## Consequences

Quick capture works without daily-note or settings work and the captured task appears in
the Tasks pane, CLI index and agenda through the same parser. The target follows the
project the user is looking at, so no hand-typed tag is needed; a settings-level capture
path or daily notes is still future work. A capture is one line, so multi-line bodies and
structured metadata prompts remain out of scope. The `app-cli` can reuse `append_capture`
when its capture command is scheduled.
