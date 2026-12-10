---
id: M11-007
title: Hardening follow-up over the M11 surfaces
phase: M11
status: doing
depends_on: [M11-006]
branch: task/M11-007-hardening-followup
---

## Goal

Close the gaps left after the M11 gate: re-entering the Calendar must reload the vault's
tasks so the Day list and month dots follow edits made in another pane, an empty day's
header label must not end in a dangling separator, deleting a multi-item `.ics` must name
the components it would remove, and the merged M8-018 task file must stop claiming it is
in progress.

## Context

- `show_calendar` loads tasks only while the `CalendarView` does not exist yet. A task
  edited in a note and then viewed again through the Calendar rail cell stays stale: the
  Day list, its count and the month dots read `self.tasks`. The Tasks pane reloads on
  every entry, so the two surfaces disagree.
- `calendar_body` builds its header's accessibility label as `"{label} · {count}"`; a day
  with no task and no event has an empty count and therefore a trailing `" · "`.
- `delete_calendar_event` refuses a resource whose `component_count` is not one with
  "several events", but `component_count` counts VTODO components too.
- M8-018's commit `4b98339` is merged on `main`; the task file still says `doing` with no
  remaining work.

## Scope

In: `app-ui/src/shell/{panes,sidebar,calendar,tests}.rs`, this task file,
`docs/tasks/M8-018-tab-strip-height.md`, `docs/PLAN.md`.

Out: new calendar features, recurrence expansion, task sorting, rail changes.

## Acceptance criteria

- [ ] Re-entering the Calendar pane reloads tasks, so a task added to a note outside the
      pane appears in the Day list, its count and the month dot without a restart.
- [ ] An empty day's header accessibility label is the day label alone, with no trailing
      separator.
- [ ] The multi-item delete refusal names events and tasks, and its test follows.
- [ ] M8-018 is marked done; its merged Result stays intact.
- [ ] Tests cover the refresh and the empty-day label; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M11-007-hardening-followup` off `main` (`a4393f4`).

## Result
