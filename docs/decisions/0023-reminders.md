# D-0023: Reminders while the app runs

- Status: accepted
- Date: 2026-11-26
- Task: M4-006

## Context

The vdir files already carry `VALARM` components, and M4-005 guarantees that editing an
event keeps them. PRODUCT asks for reminders while the app runs; stack §6 names
`notify-rust` for `VALARM` and risk 15 records that a running process is the only delivery
window until a tray, background agent or OS scheduler is chosen.

## Decision

- `CalendarEvent.alarms` exposes `ACTION:DISPLAY` alarms with a relative `TRIGGER`
  (before or after the start) or an absolute `TRIGGER;VALUE=DATE-TIME`. The alarm
  description is kept for the notification body. Other actions, `RELATED=END`,
  `REPEAT`/extra repeats, VTODO alarms and malformed alarms are ignored; ignoring an alarm
  never hides its event.
- `app-ui` starts one named thread when the app launches with a vault. Every 30 s it
  re-reads `<vault>/calendar`, using the same vdir store as the views, so external edits
  and CalDAV writes are picked up without a watcher.
- Relative alarms need an instant. UTC and named-zone starts resolve directly; floating
  starts resolve in the system zone. All-day starts have no instant, so their relative
  alarms are skipped. Recurring masters are skipped because occurrences are not expanded
  yet.
- A reminder fires only when it came due in the last 60 s. The first scan runs at launch,
  so a reminder due at launch fires and an alarm missed while the app was closed does not.
- Delivery is one `notify-rust` desktop notification per `(resource, uid, due second)`,
  with the summary as title and the alarm description (or start time) as body. The key is
  remembered for an hour, so repeated scans do not duplicate it. A failed delivery is
  logged and retried while the 60 s window lasts.
- `notify-rust` is a direct `app-ui` dependency. It is already in the tree through
  `gpui-pre-linux` 0.3.14 (4.19.0), so this adds no new crate; the stack named it for
  exactly this use. Tests never call it, and the thread is not started in tests or when no
  vault is configured.

## Consequences

Notifications are OS-level and work while the calendar view is closed, but only while the
sic process runs; risk 15 remains open for closed-app delivery. Recurring and all-day
reminders are visible as unsupported until occurrence expansion and an all-day reminder
policy land. The polling loop trades a little repeated file parsing for simplicity and
external-edit visibility; a vault watcher can replace the poll later without changing the
due-window or dedupe rules.

Shortcuts to upgrade: recurring expansion (also needed by the calendar views), all-day
reminder times, `RELATED=END`, repeated alarms, snooze/actions, and a tray or background
agent for closed-app delivery.
