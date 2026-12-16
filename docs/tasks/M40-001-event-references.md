---
id: M40-001
title: Notes reference calendar events
phase: M40
status: done
depends_on: [M39-001]
branch: task/M40-001-event-references
---

## Goal

Right-click in a note, choose Insert event reference, pick an event, and the note holds
a link that opens that event in the Calendar.

## Context

[D-0065](../decisions/0065-event-references.md). Built on M39-001's branch (not on
`main` yet), because it assumes the notes-and-calendar-only app.

## Scope

In: the editor's right-click row (vendor patch), a palette command, the event picker, the
`event:` link and its click, tests, docs.

Out: reading-view clicks, live labels, a list of a note's references, backlinks from
events.

## Acceptance criteria

- [x] Right-click menu and palette command open an event picker; Enter inserts
      `[label](event:UID)` at the caret.
- [x] Clicking the link opens the event's form in the Calendar; a missing event says so.
- [x] An empty calendar says there is nothing to reference instead of opening an empty list.
- [x] Any UID round-trips through the link.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

The vendored editor's own test (`math_events_carry_pointer_and_insert`, extended) ran
from a copy per `vendor/zorite-editor/PATCH.md`.

## Log

- 2026-12-16 agent: built and tested (815 passed in the gate; the vendored editor's test
  ran from a copy).
- 2026-12-16 agent: UI under Xephyr: the right-click menu shows Paste, Turn into,
  Insert math block, Insert event reference; the row (and the palette command) opens
  a list reading `Exam - Wed 16 Dec 14:00`; Enter wrote `[Exam - Wed 16 Dec 14:00](event:exam)`
  at the caret and marked the note unsaved; clicking the link opened `Edit event: Exam`
  in the Calendar. App and Xephyr stopped.

## Result

Shipped on `task/M40-001-event-references`, not merged. Limits are in D-0065.
