---
id: M6-006
title: Codebase audit fixes
phase: M6
status: doing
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

- [ ] Every fixed bug has a regression test or a documented reason why it is untestable.
- [ ] No path treats an unreadable, hidden or failed item as a deletion.
- [ ] No UI path discards unsaved work without a message.
- [ ] `./scripts/check.sh` passes.
- [ ] Task log and Result record the evidence and follow-ups.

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

## Result

Pending.
