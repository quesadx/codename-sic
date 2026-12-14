---
id: M29-003
title: Task dates, capture grammar and task keyboard paths
phase: M29
status: doing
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

- [ ] `- [ ] Essay 📅 2026-12-14 #school` is due 2026-12-14; `d` on it rewrites that date.
- [ ] `> - [ ] Quote task` appears in Tasks and toggles in place.
- [ ] A 2025 due date reads with its year; overdue dates are marked.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-core -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

## Result
