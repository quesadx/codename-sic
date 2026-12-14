---
id: M29-001
title: Calendar data safety and copy
phase: M29
status: doing
depends_on: []
branch: "task/M29-001-calendar-safety"
---

## Goal

No calendar action loses data or dead-ends: a series the Repeat menu cannot name stays
intact, a deleted event is recoverable, a series with a skipped day can still move, an
overnight event saves, and calendar messages speak the user's language.

## Context

D-0018 (targeted edits), D-0022 (event editor), D-0023 (reminders), D-0054 (repeat and
reminder menus), M18-004 (skip occurrence). Release audit 2026-12-14.

## Scope

In:

- `CalendarEvent.repeat` names only a plain `FREQ` rule; `BYDAY`, `UNTIL`, `COUNT` or an
  interval reads as Custom, and picking the choice already shown writes nothing.
- Delete moves the event's `.ics` to the vault `.trash/` after the hash check, like
  notes, and says so.
- Moving a series shifts its `EXDATE`s with the start; `RDATE` and moved instances still
  refuse, in plain words.
- A timed end at or before the start ends on the next day (overnight events).
- A display alarm's text is not a stale copy of the title; clearing Time on an event
  with a reminder is refused like an all-day reminder.
- "Skip this one" in the month/week grid's event menu.
- Copy: no raw UIDs, file names, "edit the .ics" advice or internal error prefixes; the
  End placeholder shows that `3pm` works.

Out: time zones, location and notes (M29-002), editing one occurrence, weekday/interval
choices in the Repeat menu, multi-day end dates in the form.

## Acceptance criteria

- [ ] A `FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=…` series shows Repeat "Custom"; saving the form
      with any field changed keeps the rule byte-identical.
- [ ] Delete leaves the event in `.trash/` and a notice names it.
- [ ] A weekly series with one skipped day moves a day later and the skip moves with it.
- [ ] `22:00` to `01:00` saves with DTEND on the next day.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-calendar -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

## Result
