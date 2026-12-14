---
id: M15-010
title: Events from the capture prompt
phase: M15
status: done
depends_on: [M15-005, M15-007]
branch: task/M15-010-capture-events
---

## Goal

The capture prompt creates an event when the input has a time or range, and a task
otherwise; the preview names which. D-0047 must be accepted before this starts.

## Context

- Times: `14:00`, `2pm`, `2:30pm`, ranges `14:00-16:00` and `2-4pm`; a bare number is
  never a time; a time with no date means today; a lone time is one hour (D-0047).
- Anchor: the active note, the hub's folder on a hub, none elsewhere. Written through the
  existing `write_calendar_event` path; the event form still edits details, categories and
  recurrence.
- The preview reads `Task · Fri 18 Dec` or `Event · Fri 18 Dec 14:00–16:00`.

## Scope

In: time and range parsing, the kind decision and preview, event creation with its link,
proptests.

Out: recurrence or categories in the prompt, `@note` targets, new calendar features.

## Acceptance criteria

- [x] `Exam fri 14:00-16:00` in a course note creates an event linked to that note, shown
      in the Calendar and in that course's hub.
- [x] `Read ch.4 fri` still creates a task; `Lab 2pm` creates a one-hour event today.
- [x] The preview names `Task` or `Event` and the date and time before Enter.
- [x] A hub creates an event linked to its folder; elsewhere it is unlinked.
- [x] `\` escapes the parse; anything unrecognised stays in the title.
- [x] Proptests for time and range parsing; test: the course-note event and the task case
      above.
- [x] X11 screenshot of the event preview recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: the M15-005 parser already read times and ranges; added `CaptureTime::end_or_hour`,
  `EventFields.end` (written on create only) and `create_event`, split out of `write_calendar_event`
  so the form and the prompt share one write path. Anchor: hub folder, else the active note,
  else none; an unlisted anchor stays unlinked. The palette row reads `Add event` for a timed line.
- 2026-12-12 agent: tests: course-note range makes a linked event and no task; `Read ch.4 fri`
  stays a task with no `calendar/`; `Lab 2pm` is a one-hour unlinked event; a hub links its folder;
  preview cases. Time and range proptests are the existing M15-005 ones. `check.sh` passes.
- 2026-12-12 agent: X11 (Xephyr) screenshot of `Exam fri 14:00-16:00`: the prompt reads
  `Event - Fri 18 Dec 14:00–16:00` (hyphen separator per M8-030, not `·`).

## Result

A time or range in the capture prompt writes an `.ics` through the calendar's create path,
linked to the hub folder or the active note; everything else stays a task. A lone time is one
hour, ending 23:xx times get no end (events stay on one day). D-0047 is still `proposed`;
this task was started on the user's instruction, so it needs the user's acceptance.
