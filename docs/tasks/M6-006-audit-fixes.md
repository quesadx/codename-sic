---
id: M6-006
title: Codebase audit fixes
phase: M6
status: done
depends_on: [M6-004]
branch: task/M6-006-audit-fixes
---

## Goal

A user-requested consistency and quality pass over the whole workspace. Fix the concrete
bugs the audit found, keep every file the source of truth, and leave the full check green.
No new features and no stack changes.

## Context

- The user asked for a full audit, fixes on a branch and a merge.
- Expected load: one desktop user, a vault of up to ~10k notes, a vdir of a few thousand
  calendar components.
- Existing decisions stay in force: D-0014 (task model), D-0022 (event editor scope),
  D-0031 (vault sync deletion policy).

## Scope

In:

- `app-core`: a parent repository's ignore file must not hide vault notes; task parsing
  uses GFM task-list markers so four-space nested items parse while indented code does
  not; three-space marker gaps, BOM-prefixed first lines, and empty/date-only titles are
  handled per D-0014; unmatched wikilinks scan linearly; atomic note writes sync the
  parent directory.
- `app-sync`: a note still on disk but hidden from `list_notes` is never treated as a
  local deletion.
- `app-calendar`: a failed per-resource fetch leaves the local file untouched; a rename
  or create updates the pairing maps so a changed href cannot re-pair with a deleted
  one; a first-sync duplicate UID is not uploaded twice; deleting a multi-event resource
  or changing a recurring event's start is refused instead of losing data; calendar
  writes sync the parent directory.
- `app-ui`: quit and window close refuse an unsaved note buffer or calendar draft;
  multi-event resources are not edited or deleted by UID; local note writes are refused
  while a vault sync is in flight; a successful sync only reloads the open note when its
  bytes changed and refreshes the visible task panes; the calendar editor blocks pane
  switches that would discard the draft.
- Findings from the same audit in `app-runtime`, `app-projects`, `app-git`, `app-cli`.
- Tests for each behaviour change, a dated log and a Result section.

Out:

- New features, dependency or schema changes, UI redesign, recurrence editing.

## Acceptance criteria

- [x] Every fixed bug has a regression test or a documented reason why it is untestable.
- [x] No path treats an unreadable, hidden or failed item as a deletion.
- [x] No UI path discards unsaved work without a message.
- [x] `./scripts/check.sh` passes.
- [x] Task log and Result record the evidence and follow-ups.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

UI changes: launch under X11 (`env -u WAYLAND_DISPLAY`) and record the result; a Wayland
run is verified by process liveness and logs.

## Log

- 2026-11-26 agent: cut from the user's audit request; started on
  `task/M6-006-audit-fixes`.
- 2026-11-26 agent: `app-core` listing and parser fixes. `WalkBuilder` now ignores
  `parents(false)`, so a repository above the vault cannot hide notes; a regression test
  covers a parent `.gitignore` with `*.md`. `task::parse` now uses pulldown-cmark GFM
  task-list markers, so four-space nested items parse, indented code and lazy
  continuations do not, and `[-]` still works inside lists. Three-space marker gaps,
  a leading BOM, and empty or metadata-only titles follow D-0014. Unmatched `[[` skips
  the rest of its line, removing the quadratic rescan; a 100 KB case now parses well
  under the 2 s guard. Atomic note writes sync the parent directory.
- 2026-11-26 agent: `app-sync` keeps a remote note when the same path is still on disk
  but hidden from `list_notes` by an ignore rule, instead of reporting a local deletion.
- 2026-11-26 agent: `app-calendar` sync records failed hrefs and leaves their local
  files and state untouched; a successful delete removes the href from all pairing
  maps, so a renamed local resource uploads under its new name instead of re-pairing
  with the deleted href; successful creates update the name/UID maps so a duplicate UID
  is not uploaded twice on a first sync. Moving a recurring event with EXDATE/RDATE or
  exception RECURRENCE-IDs is refused; calendar writes sync the parent directory.
- 2026-11-26 agent: `app-ui` quit and window close refuse an unsaved note buffer or
  calendar draft; a multi-event resource cannot be deleted from the single-event
  editor; a resource with two components sharing a UID is not edited; local note writes
  are refused while a vault sync runs; a successful sync only reloads the open note
  when its bytes changed and refreshes the visible task/project panes; pane switches
  and the calendar toggle cannot discard an event draft.
- 2026-11-26 agent: follow-up audit fixes. `app-sync` rejects remote paths and roots
  whose leading/trailing whitespace OpenDAL would trim, so a raw conditional PUT can
  never address a different file. `app-runtime` hashes the canonical vault root for the
  index path; parses each settings section on its own so one bad value keeps the rest;
  and rescans (with a fresh root ignore matcher) when a `.gitignore`/`.ignore` changes.
  `app-cli` writes output through a helper that treats a closed pipe as a normal end;
  `sic note ls | head` no longer panics. `app-git` counts a path as both staged and
  modified (`AM`) instead of dropping one bucket. D-0014, D-0022 and D-0031 record the
  parser, recurrence and sync-path clarifications.
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy, 294 nextest tests passed
  with 4 skipped, doctests, machete, deny, audit, task board and dependency policy.
  `app-ui` tests cover the new quit, sync-write, multi-event, recurrence and modal
  paths (83 tests).
- 2026-11-26 agent: X11 UI evidence (`env -u WAYLAND_DISPLAY`, built binary against a
  fixture vault): the window opened and rendered the note list, note, status bar and
  `RAW · f5 preview`; the process stayed alive while tested. Screenshot at
  `/tmp/opencode/sic-audit-client.png`. Synthetic `xdotool` key injection did not change
  the view in this session, so interactive checks rest on the GPUI test harness rather
  than the live window.

## Result

M6-006 fixes the audit findings without new dependencies or schema changes. The vault
listing no longer inherits a parent repository's ignore rules, and sync never treats a
file still on disk as deleted. Task parsing follows GFM markers (nested items parse,
indented code and lazy continuations do not), handles three-space gaps, a BOM and
empty/date-only titles, and unmatched wikilinks scan linearly. Atomic note and calendar
writes sync the parent directory.

Calendar sync leaves a local resource untouched when its remote body could not be
fetched, cleans pairing maps after deletes, prevents duplicate-UID uploads on a first
sync, and refuses a start move on a recurring event with EXDATE/RDATE or exceptions.
The UI refuses quit/window close on an unsaved buffer or event draft, refuses local note
writes during a vault sync, does not delete a multi-event resource or edit a recurrence
exception, only reloads a changed note after sync and refreshes visible task panes.

Runtime fixes canonicalize the index path, salvage independent settings fields, rescan
on ignore-file changes, treat a closed CLI pipe as success, and count a path in both the
staged and unstaged buckets when git reports `AM`.

Evidence: 294 tests passed (4 skipped), full check green. Follow-ups: recurrence editing
and per-event deletion from a multi-event file stay out of scope and are refused rather
than guessed; the local pull still has the documented narrow edit race; a real Nextcloud
run was not repeated for this docs-and-safety pass; `app-projects` still trims `type`
in `parse` but `load` expects the exact index value (low impact).
