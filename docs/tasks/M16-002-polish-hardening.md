---
id: M16-002
title: Polish and hardening round
phase: M16
status: doing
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

- [ ] The rail ends with a hairline, Hide/Show sidebar, then New note and New folder.
- [ ] Audit findings are fixed or listed under Result with the reason they were not.
- [ ] `nix develop -c ./scripts/check.sh` passes.
- [ ] Xephyr screenshots of each view are recorded in the log, or the skip is.

## Log

- 2026-12-12 agent: task written; started on `task/M16-002-polish-hardening`.
