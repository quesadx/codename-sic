---
id: M29-001
title: Calendar data safety and copy
phase: M29
status: done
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

- [x] A `FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=…` series shows Repeat "Custom"; saving the form
      with any field changed keeps the rule byte-identical.
- [x] Delete leaves the event in `.trash/` and a notice names it.
- [x] A weekly series with one skipped day moves a day later and the skip moves with it.
- [x] `22:00` to `01:00` saves with DTEND on the next day.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-calendar -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: `CalendarEvent.repeat` only names a bare `FREQ` (`bare_frequency`), so a
  BYDAY/UNTIL/interval rule reads as Custom, and the form's menu handler ignores a
  re-pick of the shown choice, so the rule is never rewritten. `update_event` shifts
  EXDATEs with the start (`shift_exdates`) and refuses only RDATEs and moved instances;
  the old "cannot move an event with recurrence dates" refusal is gone.
  `EventFields.end` rolls to the next day when not after the start (`timed_end`), and the
  form accepts an overnight end while refusing an equal one.
- 2026-12-14: Delete moves the event's `.ics` to `.trash/` (`trash_calendar_resource`),
  refuses a shared file in plain words, and a new row menu (Edit event / Skip this one /
  Delete) serves the Day row and the grid pill, so skipping works from the grid too. A
  ksic-written alarm no longer copies the summary into `DESCRIPTION`; clearing Time on a
  timed event with a reminder is refused (`timed_reminder`). Copy: no raw UID or .ics
  advice, and `event_error` drops the "invalid event: " prefix.
- 2026-12-14: tests: `only_a_bare_frequency_names_a_repeat_choice`,
  `an_end_before_the_start_lands_on_the_next_day`,
  `a_series_with_a_moved_instance_still_refuses_to_move` (app-calendar); updated
  `moving_a_recurring_event_with_exceptions_is_refused`,
  `calendar_editor_validates_and_saves_an_end_time`,
  `an_untouched_form_keeps_foreign_alarms_and_rules`,
  `editing_a_recurrence_exception_is_refused`,
  `deleting_a_multi_event_resource_is_refused`,
  `calendar_editor_creates_edits_and_deletes_events`, and
  `deleting_an_event_from_its_row_moves_it_to_the_trash` (app-ui).
- 2026-12-14: `nix develop -c ./scripts/check.sh` green.
- 2026-12-14 agent (preview Step 0): boxes rechecked against `main` (c5cb233); `nix develop -c ./scripts/check.sh` green; status set to done.

## Result

Done. A series the Repeat menu cannot name shows Custom and is never rewritten; a
series with a skipped day moves with its EXDATEs; Delete moves the file to `.trash/`
and a shared event file is refused in plain words; an event can run overnight; skipping
works from the grid; clearing Time on a timed reminder is refused; and calendar messages
carry no UIDs, file names or internal prefixes. Follow-ups (not filed): editing a moved
instance, an import that updates existing UIDs, the time-zone and location work in
M29-002.
