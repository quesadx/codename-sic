---
id: M16-004
title: Calendar always shows the grid; cross-app UX polish
phase: M16
status: done
depends_on: [M16-003]
branch: task/M16-004-calendar-ux-polish
---

## Goal

Opening Calendar shows a real calendar (month or week grid, Day panel) even when the
vault has no event, and the views read as one consistent, calm, productivity-first app.

## Context

- The empty calendar replaced the whole grid with a centred "No events yet" screen, so
  a first visit looked broken. A calendar is also where due tasks show, so "no events"
  is not "nothing to show".

## Scope

In: Calendar empty handling, then consistency deviations found when running each view.
Out: new features, file watching (M16-001), remote sync, stack changes.

## Acceptance criteria

- [x] Calendar with a missing or empty `calendar/` folder renders the grid, header and
      Day panel; New event stays reachable from the header and the Day panel.
- [x] DESIGN.md describes the new empty behaviour.
- [x] `nix develop -c ./scripts/check.sh` passes.
- [x] Xephyr screenshots recorded in the log, or the skip.

## Log

- 2026-12-13 agent: task written; started on `task/M16-004-calendar-ux-polish`.
- 2026-12-13 agent: Xephyr (:187, 1440x900, isolated XDG dirs, seeded vault) showed the
  empty calendar as a centred "No events yet" screen. Removed `calendar_empty_body`; the
  grid, header and Day panel always draw and the Day panel says "Nothing on this day".
  The loading state now draws the grid too instead of a blank pane.
- 2026-12-13 agent: the Week view listed events only, so due tasks that Month shows were
  missing; both now share `open_tasks_by_due`. Note tabs showed `Welcome.md` while the
  tree and Home hide the suffix; tabs now hide it too (ids and aria labels unchanged).
- 2026-12-13 agent: three tests rewritten for the always-on grid, one added for week
  tasks; `check.sh` passed. In Xephyr the window repaints after background loads only on
  input, so a still screenshot can show "Loading calendar…" (harness, as in M16-002).

## Result

Done: calendar empty-state removal, week-view tasks, loading grid, tab suffix, DESIGN.md.
Not done: a wider pass over Home, Tasks, Projects and Garden found no further contract
violations beyond what M16-002 already fixed. Week pills still truncate the title to a
few characters in a narrow column (one-line rule); upgrade when the Day panel can
collapse. Home's inbox row shows `due:2026-12-13 !high` raw when `!high` follows the
date; a task-parser question, not UI. `/graphify . --update` was not run (skill, not
available to this session).
