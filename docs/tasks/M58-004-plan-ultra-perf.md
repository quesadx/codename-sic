---
id: M58-004
title: Plan the ultra performance campaign as the next work
phase: M58
status: done
depends_on: [M58-003]
branch: task/M58-004-plan-ultra-perf
---

## Goal

Optimising the whole app, part by part, is the next work to execute, ahead of every feature.

## Scope

In: task files M61-001 to M61-012, PLAN "Next" reordered, M59-001 marked as step 1.
Out: starting any of them, and any measurement.

## Acceptance

- [x] One task per surface (start and idle, editor, index and search, tree and tabs,
  calendar, Garden, drawings, PDF, memory and GPU, remaining surfaces, web), plus a
  budgets and regression-gate task.
- [x] PLAN "Next" puts the campaign first, then M59-002 onward.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-19 agent: the user asked for the optimisation plan to come first. No target
  number is invented: budgets come from M59-001's head-to-head run, which is step 1.

## Result

Twelve task files written (M61-001 to M61-012) and a context line added to M59-001. Nothing started.
