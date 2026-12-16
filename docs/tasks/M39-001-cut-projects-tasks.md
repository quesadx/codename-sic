---
id: M39-001
title: Cut projects, tasks and capture; plain .ics calendar with note links
phase: M39
status: done
depends_on: []
branch: task/M39-001-cut-projects-tasks
---

## Goal

ksic is notes, a plain `.ics` calendar whose events can link to a note, and the Garden.
Projects, tasks, capture, the inbox and repository links are gone, and Home shows only
today's events and recent notes.

## Context

User-requested logical redesign, done in one session ([D-0064](../decisions/0064-notes-calendar-garden.md)).
Supersedes the project and task parts of D-0045, D-0046 and D-0052. The user decided:
cut capture entirely; remove `app-git` and `repos_root`; old folder links stay in the
`.ics` and read as stale; leave the branch unmerged for review.

## Scope

In:

- Delete `app-projects`, `app-git`, `app-core::task`, `app-core::capture`, the index
  `tasks` table (new migration), `app-ui` projects/tasks/tasks_view and their tests.
- Strip tasks and projects from Home, the calendar (Day panel, month and week cells),
  the rail, tabs, palette, menus, keys, status bar, tree (repo marks, project menu
  items), workspace state and settings (`inbox`, `repos_root`).
- The event Link picker offers notes only; `open_event_link` opens notes only.
- Welcome guide drops the capture step (three steps).
- Move the form's `parse_clock` to `app_core::clock`.
- Docs (AGENTS, PRODUCT, ARCHITECTURE, DESIGN, README), the example vault, the flake's
  `libgit2`, three unused icons.

Out:

- New features (for example "new event for this note" from the right panel).
- The calendar's VTODO preservation in `app-calendar` (kept: it protects `.ics` data).
- New screenshots for README other than the Home hero (follow-up below).

## Acceptance criteria

- [x] No Tasks, Projects or capture surface, command, key or setting remains.
- [x] Home lists today's events and recent notes; the Garden is unchanged.
- [x] Calendar reads and writes plain `.ics`; an event links to a note through a
      notes-only picker; an older folder link is kept in the file and reads as not found.
- [x] Old `workspace.json` tabs (`tasks`, `project`) and settings keys load without
      errors or warnings.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

UI: the app under a private Xephyr display on a small vault with one linked event.

## Log

- 2026-12-16 agent: started; asked the user about Home, capture, app-git, stale links
  and merging.
- 2026-12-16 agent: removed the crates, modules and surfaces bottom-up, driven by
  `cargo check`; rewrote the affected tests (Home, calendar Day panel, tab strip,
  welcome, palette rows). `scripts/check.sh` green: 812 tests passed, 6 skipped.
- 2026-12-16 agent: `concurrent_first_opens_do_not_report_a_locked_database` fails
  about half the time in isolation, on `main` too (8/20 there, 10/20 here); not caused
  by this change. Filed as M39-002.
- 2026-12-16 agent: the disk was full (target/ at 238 GB); the user approved
  `cargo clean` before the UI run.
- 2026-12-16 agent: UI under Xephyr `:119` (debug build, private config/data/state
  dirs). Small vault with one event linked to `Week 3.md`: the welcome guide reads
  "Step 1 of 3"; the rail has Home, Notes, Calendar, Garden; Home lists Today (14:00
  Exam), Recent notes and Open garden; the calendar's Day panel shows the event with
  its link button; the event form's Link picker lists "All notes" only (its search
  placeholder still said "Search projects, notes and folders"; fixed to "Search
  notes"); the Garden draws the root bed. A copy of the aged example vault gave the new
  README `home.png` (three events today, recent notes). App and Xephyr stopped.
- 2026-12-16 agent: final gate: one run hit the M39-002 flake (811/812), the rerun was
  green (812 passed, 6 skipped).
- 2026-12-16 agent: graphify's commit hook rebuilt the code graph; the doc-semantic
  `/graphify . --update` pass was not run.

## Result

Shipped on `task/M39-001-cut-projects-tasks`, not merged (the user reviews first).
Two crates and `git2`/`libgit2-sys`/`libz-sys` left the lockfile; no pins moved.
Follow-ups: [M39-002](M39-002-index-concurrent-open-flake.md); README screenshots other
than Home (`calendar-event.png` still shows a project link in its picker).
