---
id: M30-003
title: Large and odd vaults
phase: M30
status: done
depends_on: [M30-006]
branch: "task/M30-003-odd-vaults"
---

## Goal

Large vaults and odd files never crash, hang the UI or get rewritten unprompted.

## Context

Preview plan ([plans/preview.md](../archive/plans/preview.md)), Step 2.

## Scope

In: thousands of notes, non-UTF-8 and CRLF files, symlinks, a read-only file, broken frontmatter. Out: performance work beyond fixing a hang.

## Acceptance criteria

- [x] Each odd case opens or is skipped with a message, and no file changes on disk without an edit.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: built a vault with 5 000 linked notes with dated tasks, a Latin-1 note,
  CRLF, broken YAML frontmatter, an empty note, a 4 MB note, a read-only note, a
  symlinked note, a symlink to `/etc` and a symlink loop. `ksic index rebuild`
  (debug) indexed 5 006 notes in 3.4 s, warned for the Latin-1 note and the
  frontmatter, and changed no file (sha256 of every file before and after).
- 2026-12-14: Xephyr walk on the same vault (debug build): Home lists 2 505 overdue
  tasks without lag; the Latin-1 note opens to an error with Retry; broken frontmatter
  shows as text; the 4 MB note opens (about 0.5 GB RSS, ~22% CPU while idle in a debug
  build); switching away from a dirty note asks Save / Discard / Cancel. Only `.ksic/`
  state files were added; no user file changed.
- 2026-12-14: found and fixed: saving a read-only note replaced it (rename ignores the
  file's mode). `atomic_write` in `app-core::vault` and `app-calendar::store` now
  refuses a read-only target with "the file is read-only" and leaves no temp file; the
  buffer stays unsaved. Test: `a_read_only_note_is_never_replaced`. Notices for
  non-UTF-8, too-large and I/O errors name the file, not its absolute path.

## Result

Done. Large and odd vaults open without a crash or hang and nothing is rewritten
unprompted; a read-only note is no longer replaced on save. Follow-up (not filed): idle
CPU with a multi-megabyte note open, measured on a debug build only.
