---
id: M4-002
title: VTODO model and Markdown task mapping
phase: M4
status: doing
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

- [ ] A calendar containing VTODOs parses into typed todos with the expected status, dates,
      priority, completion time and categories; one malformed VTODO does not hide siblings.
- [ ] The app statuses and all six priority levels map to RFC values and back.
- [ ] `from_task` creates a parseable one-VTODO calendar whose fields map back to the same
      `TaskFields`.
- [ ] Parsing then serializing keeps unmodelled VTODO data (RRULE, VALARM, X- properties)
      and the second parse is stable.
- [ ] `./scripts/check.sh` passes.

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

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
