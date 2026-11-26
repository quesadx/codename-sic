---
id: M4-002
title: VTODO model and Markdown task mapping
phase: M4
status: done
depends_on: [M3-001, M4-001]
branch: task/M4-002-vtodo-mapping
---

## Goal

Teach `app-calendar` to read and create VTODO components and to map their fields to and
from the Markdown task model: summary, status, scheduled/start and due dates, priority,
and the project/repo/follow-up tags. This is the M3 leftover that needs the `calcard`
boundary; the result gives the vdir store, ICS export and CalDAV sync one task shape to
work with.

## Context

- Stack §6 (calcard, jiff boundary), §7 (VTODO for CalDAV, task metadata).
- D-0002 (advisory policy), D-0014 (task model and inline metadata), D-0018 (calendar
  boundary: typed views never regenerate an existing file).
- M3-005 left VTODO mapping for M4 because no `app-calendar` existed. M4-001 delivered
  the crate and its `jiff` conversions; this task adds the second component type.

## Scope

In:

- `CalendarFile::todos`: typed `CalendarTodo` views of VTODO components with UID, summary,
  description, STATUS (absent = NEEDS-ACTION), DTSTART, DUE, COMPLETED, PRIORITY,
  PERCENT-COMPLETE and CATEGORIES. A malformed VTODO returns an error for that index and
  does not hide its valid siblings.
- `TaskFields`: the Markdown-shaped task view (title, status, scheduled, due, priority,
  project, repo, follow-up) with lossless conversions for the six Obsidian priority
  levels and the three task statuses (`todo`, `done`, `cancelled`).
- `CalendarFile::from_task`: build a new one-VTODO calendar from `TaskFields`, with UID,
  DTSTAMP, SUMMARY, STATUS, date-only DTSTART/DUE, PRIORITY and prefixed CATEGORIES.
- Tests: status and priority mapping in both directions, date and date-time DUE/DTSTART,
  category prefixes, malformed-VTODO isolation, VTODO round-trip preserving RRULE/
  VALARM/X- properties, and a proptest for the title through create/serialize/parse.
- D-0019 records the mapping table, its losses and the creation-only write rule.

Out:

- Editing an existing VTODO in place, recurrence expansion, vdir discovery/store, alarms,
  VTODO serialization of Markdown notes, CalDAV and UI.
- Persisting a note-to-`.ics` link or syncing Markdown tasks automatically.
- Time-of-day due dates in `TaskFields` (the Markdown model is date-only).

## Acceptance criteria

- [x] A calendar containing VTODOs parses into typed todos with the expected status, dates,
      priority, completion time and categories; one malformed VTODO does not hide siblings.
- [x] The app statuses and all six priority levels map to RFC values and back.
- [x] `from_task` creates a parseable one-VTODO calendar whose fields map back to the same
      `TaskFields`.
- [x] Parsing then serializing keeps unmodelled VTODO data (RRULE, VALARM, X- properties)
      and the second parse is stable.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c ./scripts/check.sh
```

Record the mapping cases, the round-trip properties checked and the proptest result in the
log.

## Log

- 2026-11-25 agent: cut from the PLAN M4 order as the VTODO mapping task; started on
  branch `task/M4-002-vtodo-mapping`.
- 2026-11-25 agent: added `app-calendar/src/todo.rs`. `CalendarFile::todos` decodes VTODO
  components into `CalendarTodo` (UID, SUMMARY, DESCRIPTION, STATUS, DTSTART, DUE,
  COMPLETED, PRIORITY, PERCENT-COMPLETE, CATEGORIES) with per-todo error isolation.
  `TaskFields` maps the Markdown shape both ways via `CalendarTodo::task_fields` and
  `CalendarFile::from_task`; the latter creates one-VTODO calendars only. D-0019 records
  the mapping table and the documented losses.
- 2026-11-25 agent: `cargo test -p app-calendar` passes 16/16, including 8 new VTODO
  tests: all-field parsing, status/priority conversions (six levels, RFC buckets 3/4/6/8,
  draft states, absent STATUS, invalid PRIORITY), create/serialize/parse field round-trip,
  missing UID rejection, date-time-to-civil-date mapping, malformed-TODO isolation across
  three components, VTODO RRULE/VALARM/X- round-trip with a stable second write, and a
  64-case title proptest through create and reparse. `cargo clippy -p app-calendar
  --all-targets --all-features -- -D warnings` and `cargo fmt --all -- --check` pass.
- 2026-11-25 agent: `nix develop -c cargo nextest run --workspace` passes 151 tests
  (1 skipped), 8 more than M4-001. `nix develop -c ./scripts/check.sh` passes fmt, clippy,
  nextest, doctests, machete, deny, audit, task board and dependency policy; audit still
  reports ten allowed unmaintained-crate warnings and no new vulnerabilities.

## Result

`app-calendar` now reads and creates VTODO tasks next to VEVENTs. `CalendarTodo` keeps
DATE, UTC, TZID and floating start/due values exact, and `TaskFields` provides the
round-trip to the Markdown task model: status, the six priority levels, scheduled/due
dates and `project:`/`repo:`/`follow-up:` categories via CATEGORIES. The mapping is
lossy where the Markdown model is smaller (description, completion time, percent,
recurrence, time of day); the `.ics` file keeps everything it contained because the typed
view is never written back. `CalendarFile::from_task` is the creation-only write path for
new tasks.

Follow-ups: the vdir store and month/week views are the next M4 task files; they are not
cut yet. In-place VTODO mutation, recurrence expansion, alarms, ICS import/export, CalDAV
and note linking remain out of scope (D-0019).
