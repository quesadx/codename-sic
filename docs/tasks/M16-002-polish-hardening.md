---
id: M16-002
title: Polish and hardening round
phase: M16
status: done
depends_on: [M15-011]
branch: task/M16-002-polish-hardening
---

## Goal

The rail has its hide-sidebar, New note and New folder cells back, every view and chrome
surface follows the same design contract, and the backend defects found by an audit of
the whole app are fixed.

## Context

- M15-009 cut the rail to five cells and moved the create actions to the palette, File
  menu and `ctrl-shift-n`. In use the rail is where create and hide are reached, so the
  decision is reversed (ADR D-0049).
- The UI reads as inconsistent across Home, Tasks, Calendar, Projects, Garden and the
  chrome; DESIGN.md is the contract and the audit measures code against it.

## Scope

In: the rail cells, deviations from DESIGN.md found by the audit, backend hardening
findings with a verified failure, DESIGN.md and tests for what changes.

Out: new features, file watching (M16-001), remote sync, stack changes.

## Acceptance criteria

- [x] The rail ends with a hairline, Hide/Show sidebar, then New note and New folder.
- [x] Audit findings are fixed or listed under Result with the reason they were not.
- [x] `nix develop -c ./scripts/check.sh` passes.
- [x] Xephyr screenshots of each view are recorded in the log, or the skip is.

## Log

- 2026-12-12 agent: task written; started on `task/M16-002-polish-hardening`.
- 2026-12-13 agent: baseline `check.sh` green before any change. Three read-only audits
  (backend, UI chrome, UI views) ran against DESIGN.md; the backend findings became
  M16-003 in its own worktree.
- 2026-12-13 agent: rail. Restored Hide/Show sidebar, New note and New folder behind
  hairlines at the bottom (D-0049). Notes now reveals and focuses the tree instead of
  toggling it, so no two cells share an action; only the five view cells report a
  selected state; every cell tooltip is `Name - description`. The rail test now covers
  all eight cells, no overlap at the 640x480 minimum window, and both create prompts.
- 2026-12-13 agent: consistency. Tasks gets the shared 32px content-fill header with
  12px inset (it had 4px and no minimum height); its text `Capture task` became a ghost
  `+ Capture` button (the prompt takes events too). Calendar and hub headers lose their
  Close cell, the hub shows Remove project only for a missing folder. Calendar's
  confirmation was accent-coloured, now muted; `+n`, the event hover and the hub progress
  bar no longer use the accent. Dates are day-first and unpadded everywhere (week label
  `23 Nov - 29 Nov 2026`, hub event rows, `next 1 Dec`). Backlinks and Garden errors
  offer Retry; Garden and Home loading read `Loading <noun>…`; the conflict actions are
  buttons, not accent text; tab close controls have tooltips; File items that open a
  prompt end in an ellipsis; the Home Garden link is a 24px row with the hover fill.
- 2026-12-13 agent: a calendar test (`a_multi_day_event_renders_on_every_covered_day`)
  assumed tomorrow shares today's Monday-first week, so it failed every Sunday; it now
  computes the expected count. Other tests read the wall clock the same way and are a
  known fragility (see Result).
- 2026-12-13 agent: X11 (Xephyr :177, 1440x900, isolated XDG dirs) screenshots in
  `/tmp/claude-1000/-home-quesadx-github-codename-sic/6d6d2686-9b91-43a2-b4b1-8ce7c78eccc3/scratchpad/`:
  `tasks.png`, `calendar2.png`, `hub.png`, `projects.png` (rail with its bottom group on
  every view). In Xephyr (no window manager) the window does not repaint after a
  background load until input arrives, so one shot caught `Loading calendar…`; a mouse
  move showed the grid. That is the harness, not the app.

- 2026-12-13 agent: `nix develop -c ./scripts/check.sh` passed (all checks).

## Result

Done: the rail request and the audit items above. Not done, with the reason:

- `↳` and `↻` prefixes in calendar pills stay glyphs: a pill is one text run, an icon
  needs the pill restructured. Upgrade when the pill becomes a row.
- The date picker stays a 24rem popover rather than the 32rem dialog; it is a pick, not
  a decision. DESIGN should say so when it is next touched.
- Status-bar cells, the panel's empty state and the `sidebar-empty` id remain
  copy-pasted blocks: no visible effect, a refactor for its own task.
- Tests that read the wall clock (`ZonedDateTime::now()`) can fail on a weekday or a
  month edge as the one above did. File a task to inject a clock.
