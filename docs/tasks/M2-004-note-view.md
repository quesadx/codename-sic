---
id: M2-004
title: Read-only note view
phase: M2
status: done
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

- [x] Selecting a note renders its Markdown content and path in the content pane.
- [x] Empty, loading and error states are distinct and never panic.
- [x] Status bar count updates with the selected note.
- [x] Headless tests cover load, switch and deleted-file behaviour.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the fixture note, the rendered heading/list, and the deleted-file message.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.
- 2026-11-25 agent: branch `task/M2-004-note-view`; started.
- 2026-11-25 agent: `Shell` now keeps `NoteView { path, body }` with
  `Loading | Loaded(NoteContent) | Error(String)`. The initial selection loads
  synchronously at startup; later selections (keyboard, click, palette, reload) read on
  the background executor through `Vault::read_note`, with a per-read id so a stale
  result cannot replace a newer note. The content pane has a `note-path` header,
  `TextView::markdown(..).scrollable(true)` body, and distinct `content`,
  `content-empty`, `note-loading` and `note-error` states. The status bar appends word
  and character counts only when a note is loaded.
- 2026-11-25 agent: `cargo test -p app-ui` passes 13/13, including
  `selecting_a_note_loads_text_hash_and_counts` (fixture `# Alpha\n\n- one\n- two`,
  text and hash equal `Vault::read_note`, status `6 words · 20 chars`),
  `switching_notes_replaces_text_and_hash` (`folder/beta.md`, `Beta body\n`, hash
  changes, status `2 words · 10 chars`), and
  `deleted_note_shows_an_error_and_stays_usable` (removed `alpha.md`, re-read shows
  `failed to read note`, moving to `folder/beta.md` recovers).
- 2026-11-25 agent: X11 run against `/tmp/sic-fixture` with
  `alpha.md` = `# Alpha note`, a paragraph with bold/link, `## Checklist` with `- one`
  and `- two`, then `1. first step` / `2. second step`. The pane rendered the heading,
  bold text, link, bullet list and numbered list; the path header read `alpha.md` and
  the status bar `sic-fixture · 6 notes · 24 words · 143 chars`. After deleting
  `alpha.md` and re-selecting it, the inline red error read
  `failed to read note /tmp/sic-fixture/alpha.md: No such file or directory (os error 2)`
  and the app kept responding. Screenshots: `/tmp/sic-m2-004-initial.png`,
  `/tmp/sic-m2-004-alpha3.png`, `/tmp/sic-m2-004-error.png`.
- 2026-11-25 agent: `./scripts/check.sh` passes (fmt, clippy, nextest, doctests,
  machete, deny, audit, dependency policy).

## Result

The content pane now shows the selected note: a vault-relative path header and
Markdown rendered by `gpui_component::text::TextView`, with empty, loading and inline
error states. `Shell.note` keeps the `NoteContent` (text and blake3 hash) for the
editor task, and the status bar adds word/character counts. Reads after startup run on
the background executor and are discarded if the selection has moved on. Follow-up:
M2-005 adds editing and atomic save on top of the stored `NoteContent`.
