---
id: M8-021
title: Switch notes without a loading flash
phase: M8
status: done
depends_on: []
branch: task/M8-021-note-switch-flicker
---

## Goal

Changing notes in the same tab flashes `Loading note…` for a frame, and the status
bar's words, chars and Ln/Col cells vanish and come back. Read the replacement note
before swapping the tab so the new text and counts appear in one frame.

## Context

- `open_note` (`app-ui/src/shell/tabs.rs`) repoints the active tab and calls
  `start_load`, which sets `NoteBody::Loading`, notifies, then reads the file on the
  background executor.
- The next frame therefore renders `note-loading`, and `status_bar` only shows words,
  chars and the caret while the body is `Loaded`.
- `Vault::read_note` is one open plus a blake3 hash (23 µs warm on the 5,000-note
  benchmark); `save_note` and `reload_note` already read synchronously on the UI
  thread behind a `shortcut:` comment.

## Scope

In: `app-ui/src/shell/tabs.rs`, `app-ui/src/shell/tests.rs`, this task file.

Out: the async load for brand-new tabs, the watcher, save/reload, the index.

## Acceptance criteria

- [x] A replace-switch reads the note and swaps the body in the same call; the first
      rendered frame after the switch shows the new text and counts, with no
      `note-loading`.
- [x] A test renders the frame right after the switch and asserts the new note is
      already there.
- [x] X11 run: switching notes shows no loading text and no status-cell gap.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-021-note-switch-flicker` off `main` (`c600c50`).
- 2026-12-09 agent: reproduced headlessly: after `up`/`enter`, the next frame had
  `note-loading` and `status-vault` read `"2 notes"` (no words, chars or caret).
- 2026-12-09 agent: `open_note`'s replace branch and both dirty-prompt branches now
  call a new `load_replace`, which bumps `load_id` (so an older async read cannot land
  after it), reads with `vault.read_note` and calls `set_loaded` before returning.
  Brand-new tabs still use the async `start_load` and its loading state.
- 2026-12-09 agent: new test
  `switching_notes_paints_the_new_note_without_a_loading_frame` renders the first frame
  after `up`/`enter` and asserts no `note-loading`, the editor is present, and the
  status bar already reads beta's 2 words and 10 chars plus the caret cell. It failed
  against the old async path.
- 2026-12-09 agent: `cargo test -p app-ui --lib`: 195 passed.
- 2026-12-09 agent: X11 evidence under Xvfb `:99` + openbox, vault
  `/tmp/opencode/sic-m8-019-vault`: clicked `beta` in the sidebar and captured 30
  frames (`/tmp/opencode/sic-m8-021-run/frames/`). Frame 01 is alpha; every frame from
  02 on is the fully loaded beta with `4 words`, `21 chars` and `Ln 1, Col 1` — no
  loading text and no status-cell gap. The two alternating hashes are the caret blink.
- 2026-12-09 agent: `./scripts/check.sh` green (fmt, clippy, nextest, doctests,
  machete, deny, audit, board, dependency policy).

## Result

Done. Replacing the active note now reads it and swaps the tab body in the same call,
so the first frame after the click already shows the new text, word/char counts and
Ln/Col. The intermediate `Loading note…` frame and the status bar's collapsed cells are
gone. Brand-new tabs keep the async load and its loading state. Both dirty-close prompt
branches use the same synchronous replace path.

Ceiling: the replace read runs on the UI thread, like `save_note` and `reload_note`; a
local read is about 20 µs, but a vault on a slow mount would freeze for the read. The
`shortcut:` comment on `load_replace` marks it; a deferred body swap behind the existing
`start_load` is the upgrade if slow mounts matter.
