---
id: M4-006
title: Event reminders while the app runs
phase: M4
status: doing
depends_on: [M4-003]
branch: task/M4-006-reminders
---

## Goal

Notify the user shortly before a timed calendar event starts, using the `VALARM` entries
already stored in the vdir `.ics` files. Reminders fire only while sic is running; no OS
scheduler, tray or background process is added. This is the "reminders while the app
runs" feature named in PRODUCT and stack §6 (risk 15).

## Context

- Stack §6 (`notify-rust` for `VALARM`, reminders only while running), §13 (`app-ui` is the
  only GPUI crate; `app-calendar` owns iCalendar).
- PRODUCT: calendar reminders while the app runs; local-first, files are the truth.
- D-0018 (typed views are read-only), D-0020 (vdir store), D-0021 (fixed
  `<vault>/calendar`), D-0022 (event editor keeps `VALARM` untouched).
- M4-003 delivered `CalendarStore`; M4-005 keeps nested components when editing. The
  typed `CalendarEvent` currently does not expose alarms.

## Scope

In:

- `app-calendar`: `Alarm { trigger, description }` and `AlarmTrigger::{Before, After,
  Absolute}`. `CalendarEvent.alarms` is decoded from the VEVENT's `VALARM` children via
  `component_ids`. Relative triggers use the offset's sign; absolute triggers reuse the
  date-time parser. Only `ACTION:DISPLAY` with a valid `TRIGGER` is exposed.
- Unsupported or malformed alarms are ignored without failing the event: `RELATED=END`,
  `REPEAT`/repeated alarms, non-`DISPLAY` actions and invalid triggers.
- `app-ui/src/reminders.rs`: scan `<vault>/calendar` on a background thread every 30 s
  while the app runs. For each non-cancelled, non-recurring VEVENT with resolved start
  (floating times use the system zone), compute each alarm's due instant.
- A reminder is due when `due <= now` and `now - due <= 60 s`; the first scan happens at
  startup, so a reminder due at launch fires, while one missed before launch does not.
- Send one desktop notification per `(resource, uid, due)` with the event summary as
  title and the alarm description (or the start time) as body. Duplicate scans do not
  repeat it; a failed notification is logged and retried within the window.
- Missing calendar folders, unreadable resources and malformed events are logged and
  skipped; the loop keeps running.
- The thread starts in `app_ui::run` only when a vault is configured, so tests never
  touch D-Bus.
- Tests: relative before/after and absolute triggers, non-DISPLAY and `RELATED=END`
  ignored, malformed alarm does not hide its event; scan due-window in/out, dedupe,
  recurring master skipped, all-day relative alarm skipped, missing folder empty.
- D-0023 records the reminder policy and its limits.

Out:

- Recurring-event expansion for reminders (the calendar views do not expand recurrence
  yet either), all-day relative alarms, `RELATED=END`, `REPEAT`, VTODO alarms, snooze,
  in-app notification UI, notification actions, and any reminder while the app is
  closed (risk 15 stays open).
- Editing alarms in the event editor; `VALARM` already survives edits untouched.
- CalDAV, ICS import/export and multiple collections.

## Acceptance criteria

- [ ] `CalendarEvent.alarms` exposes `ACTION:DISPLAY` relative and absolute triggers, and
      an unsupported alarm neither hides its event nor changes the written `.ics`.
- [ ] With a vault open, a reminder due within the last minute produces one desktop
      notification; later scans do not repeat it.
- [ ] The background loop survives a missing `calendar/` folder and malformed resources,
      and it does not run in tests or without a vault.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Record notification delivery and any X11 evidence in the log.

## Log

- 2026-11-26 agent: cut as the next M4 task (reminders, then ICS import/export, then
  CalDAV); started on branch `task/M4-006-reminders`.
