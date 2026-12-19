---
id: M58-009
title: Merge the performance campaign into fewer sessions
phase: M58
status: done
depends_on: [M58-008]
branch: task/M58-009-merge-campaign
---

## Goal

The campaign runs in seven sessions instead of fourteen.

## Scope

In: merge M61-013 into M61-001, M61-003 and M61-004 into M61-002, M61-010 into M61-005,
M61-007 and M61-008 into M61-006, M61-012 into M61-011; PLAN and AGENTS order; the merged
files keep every part's goal, context and work. Out: any measurement or code.

## Acceptance

- [x] No part was dropped (each is a numbered part with "was M61-xxx").
- [x] PLAN and AGENTS.md list the seven tasks in order; `status.sh` shows no dangling dependency.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-19 agent: the user asked for fewer sessions. The one-task-per-session rule is
  stretched on purpose; each merged task says to finish parts in order and file the unfinished
  remainder as a new `todo` task. The seven absorbed task files (all `todo`, unstarted, made
  earlier the same day) were removed with git, so they are in history.

## Result

Seven tasks: M59-001, M61-001, M61-009, M61-002, M61-005, M61-006, M61-011.
