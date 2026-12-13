---
id: M15-010
title: Events from the capture prompt
phase: M15
status: doing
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

- [ ] `Exam fri 14:00-16:00` in a course note creates an event linked to that note, shown
      in the Calendar and in that course's hub.
- [ ] `Read ch.4 fri` still creates a task; `Lab 2pm` creates a one-hour event today.
- [ ] The preview names `Task` or `Event` and the date and time before Enter.
- [ ] A hub creates an event linked to its folder; elsewhere it is unlinked.
- [ ] `\` escapes the parse; anything unrecognised stays in the title.
- [ ] Proptests for time and range parsing; test: the course-note event and the task case
      above.
- [ ] X11 screenshot of the event preview recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
