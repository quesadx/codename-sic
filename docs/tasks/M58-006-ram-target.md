---
id: M58-006
title: Set the RAM goal for the performance campaign
phase: M58
status: done
depends_on: [M58-005]
branch: task/M58-006-ram-target
---

## Goal

The RAM work has a number to reach: idle `RssAnon` 7.0 MB (stretch 6.0 MB) from 9.8 MB.

## Scope

In: the goal table, its derivation from `docs/RAM.md` and the ownership of RAM (M61-009,
not M61-001) in the task files; PLAN. Out: any measurement or code.

## Acceptance

- [x] The goal and stretch are in M61-009 with the method and the reasoning.
- [x] PLAN states the numbers.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-19 agent: the 7.0 MB goal is RAM.md's 9.8 MB minus about 2.5 MB of identified
  heap, arena, stack and start-up savings (all estimates); 6.0 MB is the stretch because it
  needs the driver's 2.5 MB of relocations gone. The README must not quote either number
  until a run reaches it.

- 2026-12-19 agent: superseded the same day by M58-007: the user asked for ultra, so the
  goal is 6.0 MB and the stretch 4.0 MB.

## Result

Goal set. Nothing measured or changed.
