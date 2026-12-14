---
id: M29-003
title: Task dates, capture grammar and task keyboard paths
phase: M29
status: done
depends_on: []
branch: "task/M29-003-tasks-correctness"
---

## Goal

Every task shows under the right date, capture reads what people type, and Tasks is
usable from the keyboard alone.

## Context

D-0037 (task metadata), D-0039 (date surfaces), D-0047 (shared item row), M15-004/005,
M26-001 (Today set). Release audit 2026-12-14.

## Scope

In:

- `app-core/src/task.rs`: a due/scheduled date is read when tags, a `^block-id`, a `✅`
  date or other metadata follow it; setting a due date replaces the existing `📅` instead
  of adding a second one. Tasks inside blockquotes and callouts (`> - [ ] x`) are parsed
  and toggled.
- Rows show the year for a date outside the current year and mark overdue dates.
- Tasks' "today" follows the clock past midnight, as Home does.
- A scheduled date counts in Today/Upcoming/Overdue when there is no due date.
- Home's "more in Tasks" counts only tasks; Inbox "more" opens the inbox note.
- Capture: `next fri`, a trailing `#tag`, `!medium`; an event preview shows no priority it
  will not store.
- Enter / Open on a task row opens the note at the task's line.
- Palette commands for the Tasks filters (Today, Upcoming, Overdue, No date, Done).
- Copy: "Done" filter naming vs cancelled tasks, duplicate palette entries, capture
  placeholder that also creates events, unsaved-toggle message names the note.

Out: task delete/edit from the list (the note opens at the line), recurring tasks,
priority sorting rules beyond the existing order.

## Acceptance criteria

- [x] `- [x] Essay 📅 2026-12-14 #school` is due 2026-12-14; `d` on it rewrites that date.
- [x] `> - [x] Quote task` appears in Tasks and toggles in place.
- [x] A 2025 due date reads with its year.
- [x] `./scripts/check.sh` passes.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-core -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: `app-core/src/task.rs`: metadata is read wherever it sits after the
  description (`field_at`/`word_start`), so tags, block ids and later emoji fields no
  longer hide a `📅`; `d` rewrites the one field in place. `marker()` accepts blockquote
  prefixes (`>`, `> >`), so callout checklists are tasks. `app-core/src/capture.rs`:
  phrase tokens (`next fri`, `next week`, `in 2 days`, `dec 18`), `MM/DD`, tags skipped
  without ending the scan, and `!highest`/`!medium`/`!lowest`; a line that is all
  metadata keeps its first word as the title.
- 2026-12-14: `app-ui`: row dates carry the year from an earlier year
  (`dated_short_date`) and the day is recomputed per render and per row
  (`shell::today`, `tasks_day`), so Today/Overdue follow midnight; a scheduled date
  counts as the task's date in the filters; Home's "more" links count their own kind
  (tasks to Tasks, events to Calendar) and Inbox's opens the inbox; an event preview
  shows no priority; Enter opens the note at the task (pending caret) and says so when
  the note is gone; palette commands for the five filters; a refused toggle names the
  note and a busy one says it is saving; the capture prompt says task or event; the Done
  filter's empty state says "Nothing done or cancelled"; the duplicate "Tasks by due"
  palette row is gone.
- 2026-12-14: tests: `a_due_date_is_read_before_tags_and_other_fields`,
  `tasks_inside_blockquotes_and_callouts_are_tasks`,
  `the_way_people_say_next_and_in_is_read`, `a_tag_does_not_hide_a_date_before_it`,
  `spoken_priority_names_are_read` (app-core); `a_task_row_names_its_project_note_and_date`,
  `opening_a_task_puts_the_caret_on_its_line`, the preview case in
  `the_preview_names_the_kind_date_and_priority`, and the updated filter tests
  (app-ui).
- 2026-12-14: `nix develop -c ./scripts/check.sh` green.
- 2026-12-14 agent (preview Step 0): boxes rechecked against `main` (c5cb233); `nix develop -c ./scripts/check.sh` green; status set to done.

## Result

Done. Due and scheduled dates are read before tags, block ids and other fields and are
rewritten in place; blockquote and callout checklists are tasks; capture reads `next
fri`, `next week`, `in 2 days`, `dec 18`, `MM/DD`, a trailing tag and the full priority
names; task rows show the year for an older date, follow the clock past midnight, count
a scheduled date, and Enter lands the caret on the task; Home's "more" links and the
palette cover their surfaces. Follow-up (not filed): overdue dates have no colour of
their own, because DESIGN gives danger to failures; a task's priority cannot be set
from the list yet.
