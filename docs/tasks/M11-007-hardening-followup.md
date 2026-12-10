---
id: M11-007
title: Hardening follow-up over the M11 surfaces
phase: M11
status: done
depends_on: [M11-006]
branch: task/M11-007-hardening-followup
---

## Goal

Close the gaps left after the M11 gate: re-entering the Calendar must reload the vault's
tasks so the Day list and month dots follow edits made in another pane, the project view
tab must reload tasks the same way, an empty day's header label must not end in a dangling
separator, deleting a multi-item `.ics` must name the components it would remove, marking
a folder that already holds a project must be refused instead of writing a nested marker,
and the merged M8-018 task file must stop claiming it is in progress.

## Context

- `show_calendar` loads tasks only while the `CalendarView` does not exist yet. A task
  edited in a note and then viewed again through the Calendar rail cell stays stale: the
  Day list, its count and the month dots read `self.tasks`. The Tasks pane reloads on
  every entry, so the two surfaces disagree.
- The calendar view tab goes through `show_calendar`, but the project view tab goes
  through `show_project_view`, which only flips the surface flags. A task edited while a
  note tab hid the project page leaves the page's open/closed counts stale when the tab
  brings it back.
- `calendar_body` builds its header's accessibility label as `"{label} · {count}"`; a day
  with no task and no event has an empty count and therefore a trailing `" · "`.
- `delete_calendar_event` refuses a resource whose `component_count` is not one with
  "several events", but `component_count` counts VTODO components too.
- `app_projects::create` and the tree's `can_use_as_project` check only the folder and its
  ancestors. Marking a parent of an existing project writes a second marker; the loader
  then reports the inner project as nested and drops it from the list.
- M8-018's commit `4b98339` is merged on `main`; the task file still says `doing` with no
  remaining work.

## Scope

In: `app-ui/src/shell/{panes,tabs,sidebar,calendar,projects,tests}.rs`,
`app-projects/src/lib.rs`, this task file, `docs/tasks/M8-018-tab-strip-height.md`,
`docs/PLAN.md`.

Out: new calendar features, recurrence expansion, task sorting, rail changes.

## Acceptance criteria

- [x] Re-entering the Calendar pane reloads tasks, so a task added to a note outside the
      pane appears in the Day list, its count and the month dot without a restart.
- [x] Reopening the project page from its view tab reloads tasks, so its open and closed
      counts follow a note edit made while a note tab hid the page.
- [x] An empty day's header accessibility label is the day label alone, with no trailing
      separator.
- [x] The multi-item delete refusal names events and tasks, and its test follows.
- [x] M8-018 is marked done; its merged Result stays intact.
- [x] Marking a folder that already holds a project is refused instead of writing a
      nested marker; the tree menu stops offering it.
- [x] Tests cover both refreshes, the empty-day label, the project guard and the refusal
      copy; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M11-007-hardening-followup` off `main` (`a4393f4`).
- 2026-12-10 agent: `show_calendar` reloads tasks on every entry; `load_tasks` keeps the
  Day list rows while dashboard reloads, as it already did for the project page. New
  test `calendar_reentry_reloads_tasks_from_disk` fails on the old path with the header
  reading `2 open tasks` while the note holds three.
- 2026-12-10 agent: the project view tab now takes the same combined project/task pass.
  New test `project_view_tab_refreshes_tasks_after_a_note_edit` fails before the fix
  (`2 closed tasks` instead of `3`).
- 2026-12-10 agent: an empty day's header label is the day label alone; the empty-state
  test asserts the exact label. The multi-item `.ics` refusal now says "more than one
  event or task", matching `component_count`'s VEVENT+VTODO count.
- 2026-12-10 agent: `app_projects::create` walks the vault and refuses a folder that
  already contains a marker (`CreateError::Contains`); `can_use_as_project` stops
  offering the action for that folder. Crate test
  `create_refuses_a_folder_that_already_contains_a_project` and UI test
  `a_folder_holding_a_project_cannot_become_one` cover it.
- 2026-12-10 agent: M8-018's file says `done`; its commit `4b98339` was already merged.
- 2026-12-10 agent: `cargo test -p app-ui --lib`: 229 tests pass; `cargo test -p
  app-projects`: 12 pass.
- 2026-12-10 agent: X11 evidence (`env -u WAYLAND_DISPLAY`, `:0`, vault
  `/tmp/opencode/m11-007-vault`):
  `m11-007-03-calendar.png` (Day list: `1 open task`, `today task` due 2026-12-10);
  `m11-007-04-notes-lens.png` (Notes rail selected, Calendar content still open);
  then `- [ ] late task 📅 2026-12-10` was appended to `tasks.md` from the shell while
  the app ran, and the Calendar rail was clicked again;
  `m11-007-07-calendar-refreshed.png` shows `2 open tasks` with `today task` and
  `late task` rows — the Day list reloaded on re-entry without a restart.
- 2026-12-10 agent: final `./scripts/check.sh` green.

## Result

Done. The two dashboards now reload their task data when they are re-entered: the
Calendar rail and its view tab run the task load on entry, and the project view tab takes
the same combined project/task pass, so the Day list, month dots and project counts follow
an edit made in another pane. The Day list header no longer ends in a dangling separator
on an empty day, the multi-item `.ics` refusal names events and tasks, a folder that
already contains a project cannot be marked as one (new `CreateError::Contains` and a
hidden tree action), and M8-018 is recorded as done.

Verification: `calendar_reentry_reloads_tasks_from_disk` fails before the fix with
`2 open tasks` and passes after; `project_view_tab_refreshes_tasks_after_a_note_edit`
fails with `2 closed tasks` instead of `3`; the empty-day label, crate guard and UI guard
tests pass; `cargo test -p app-ui --lib` 229 tests and `cargo test -p app-projects` 12
tests pass; `./scripts/check.sh` is green. The X11 run recorded
`m11-007-03-calendar.png`, `m11-007-04-notes-lens.png` and
`m11-007-07-calendar-refreshed.png` under `/tmp/opencode/`: one due task, a Notes lens
switch while the Calendar stayed open, an external append, and `2 open tasks` after the
Calendar rail was clicked again.
