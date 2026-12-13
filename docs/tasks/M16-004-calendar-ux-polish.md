---
id: M16-004
title: Calendar always shows the grid; cross-app UX polish
phase: M16
status: doing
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

- [ ] Calendar with a missing or empty `calendar/` folder renders the grid, header and
      Day panel; New event stays reachable from the header and the Day panel.
- [ ] DESIGN.md describes the new empty behaviour.
- [ ] `nix develop -c ./scripts/check.sh` passes.
- [ ] Xephyr screenshots recorded in the log, or the skip.

## Log

- 2026-12-13 agent: task written; started on `task/M16-004-calendar-ux-polish`.
