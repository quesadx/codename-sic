---
id: M4-003
title: vdir calendar store
phase: M4
status: done
depends_on: [M4-001]
branch: task/M4-003-vdir-store
---

## Goal

Add the local vdir storage layer to `app-calendar`: one `.ics` file per event or todo in a
calendar folder, with discovery, parsed reads, atomic create/update/guarded delete, and
content hashes so a stale editor cannot overwrite a concurrent change. This is the local
source of truth the month/week views and event editor read and write; CalDAV sync reuses
the same resource shape later.

## Context

- Stack §6 (vdir layout: one `.ics` per event/todo in a calendar folder) and §13
  (`app-calendar` owns vdir).
- D-0018 (typed views are read-only; a write keeps the parsed components) and D-0019
  (VTODO files use the same store).
- AGENTS.md: atomic writes via same-directory temp + sync + rename; never silently
  overwrite; files are the source of truth.

## Scope

In:

- `CalendarStore` over one vdir collection folder: `open`, `create`, `root`.
- `list_calendars`: sorted names of visible `.ics` files; metadata files (`displayname`,
  `color`), dotfiles/temp files, non-`.ics` files, directories and symlinks are skipped.
- `read_calendar`: parse one file and return `StoredCalendar { name, calendar, hash }`;
  a malformed file reports its name and does not affect the others.
- `create_calendar`: write a new file atomically and never replace an existing one.
- `update_calendar` and `delete_calendar`: require the hash from the last read; a stale
  hash returns a conflict and leaves the file untouched.
- Resource names are one relative `.ics` file name; traversal, absolute paths and
  symlinked resources are rejected.
- Tests with a temp directory: list filtering/sorting, create/read round-trip including
  X- properties, no-overwrite, stale update/delete, missing files, bad names and escapes,
  malformed-file error, folder open/create errors.
- D-0020 records the layout, hash rule and conflict behaviour.

Out:

- Multiple calendar discovery, `displayname`/`color`, recurrence expansion, month/week
  UI, event editing, reminders, ICS import/export, CalDAV and network.
- Generating a resource name from a UID; the caller picks it.
- Automatic conflict copies for sync merges; a local stale write returns an error instead
  of adding a second `.ics` that a server would read as a duplicate event.

## Acceptance criteria

- [x] A calendar folder lists only its visible `.ics` resources, sorted, and reads each
      into a parsed `CalendarFile` with a content hash.
- [x] Create writes atomically and refuses to replace an existing file; update and delete
      succeed only with the matching hash and leave the file unchanged on a mismatch.
- [x] Names that escape the folder or are not a single `.ics` file are rejected.
- [x] A malformed `.ics` reports its own error while other files stay readable.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c ./scripts/check.sh
```

Record the store cases and the atomic/conflict behaviour checked in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M4 order as the vdir store task; started on branch
  `task/M4-003-vdir-store`.
- 2026-11-25 agent: added `app-calendar/src/store.rs`. `CalendarStore` opens or creates a
  collection folder, `list_calendars` returns sorted visible `.ics` resources, and
  `read_calendar` returns the parsed `CalendarFile` with the blake3 hash of the exact bytes.
  `create_calendar` uses a same-directory temp file, syncs, hard-links it into place (never
  replaces) and removes the temp name; `update_calendar` and `delete_calendar` require the
  hash from the last read and leave the file untouched on a mismatch. Resource names must
  be one relative `.ics` file; traversal, absolute paths, hidden names and symlinks are
  rejected. D-0020 records the layout, hash rule and why local conflicts do not create a
  second `.ics`.
- 2026-11-25 agent: `cargo test -p app-calendar` passes 25/25, including 9 new store tests:
  folder open/create errors, list filtering/sorting, symlink skip/reject, create/read with
  an X- property preserved, create no-overwrite with no leftover temp files, stale update
  and delete, matching-hash update and delete, missing files, invalid names, and one bad
  `.ics` isolated from a good sibling. `cargo clippy -p app-calendar --all-targets
  --all-features -- -D warnings` and `cargo fmt --all -- --check` pass.
- 2026-11-25 agent: `nix develop -c cargo nextest run --workspace` passes 160 tests
  (1 skipped), 9 more than M4-002. `nix develop -c ./scripts/check.sh` passes fmt, clippy,
  nextest, doctests, machete, deny, audit, task board and dependency policy; audit still
  reports ten allowed unmaintained-crate warnings and no new vulnerabilities.

## Result

`app-calendar` now owns the local vdir store. `CalendarStore` treats one folder as one
calendar collection: it lists visible `.ics` resources, parses each on demand, and returns
the resource hash alongside the parsed `CalendarFile`. New files are written through a
same-directory temp file and hard-linked into place, so an existing resource is never
replaced; updates and deletes require the hash from the last read and return `Conflict`
without touching the file when it changed. Malformed resources fail alone, and names that
are not a single relative `.ics` file or that are symlinks are rejected.

Follow-ups: month/week views and the event editor are the next M4 task files; they are not
cut yet. Multiple collection discovery (`displayname`, `color`), conflict copies for sync
merges, recurrence expansion, reminders, ICS import/export and CalDAV remain out of scope
(D-0020). The hash check is not a cross-process lock; one app writes a folder at a time.
