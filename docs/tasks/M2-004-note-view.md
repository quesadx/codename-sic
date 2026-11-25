---
id: M2-004
title: Read-only note view
phase: M2
status: doing
depends_on: [M2-002]
branch: "task/M2-004-note-view"
---

## Goal

Show the selected note in the content pane: rendered Markdown, a path header and simple
metadata, with clear empty and error states. Read-only, so the editor can arrive without
changing the shell again.

## Context

- Stack §4 (`gpui-component` Markdown `TextView` for reading), §5 (files are truth).
- `Vault::read_note` returns text plus the exact-bytes hash; keep the hash for M2-005.
- Wikilinks, callouts and embeds are extension work, not this task.

## Scope

In:

- Load the selected note with `Vault::read_note`; render Markdown through
  `gpui_component::text::TextView::markdown` in a scrollable content pane.
- Header with the vault-relative path; status bar adds word/character count.
- Empty state when nothing is selected, loading state while a note is read, and an inline
  error for missing/unreadable/invalid-UTF-8 files. A failed read never closes the app.
- Keep the loaded `NoteContent` (text and hash) in view state for the editor task.
- Headless tests with a temp vault: selecting a note loads its text and hash, switching
  notes replaces both, and a deleted file shows the error while the app stays alive.

Out:

- Editing, saving, live preview, syntax highlighting, clickable links.
- Backlinks, outline, tags/frontmatter display.

## Acceptance criteria

- [ ] Selecting a note renders its Markdown content and path in the content pane.
- [ ] Empty, loading and error states are distinct and never panic.
- [ ] Status bar count updates with the selected note.
- [ ] Headless tests cover load, switch and deleted-file behaviour.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the fixture note, the rendered heading/list, and the deleted-file message.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
