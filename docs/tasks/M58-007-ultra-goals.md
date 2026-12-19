---
id: M58-007
title: Raise the campaign to ultra: lower RAM goals and the ultra rule
phase: M58
status: done
depends_on: [M58-006]
branch: task/M58-007-ultra-goals
---

## Goal

The campaign's goals match "ultra optimized": idle `RssAnon` 6.0 MB (stretch 4.0 MB), total
resident 60 MB (stretch 40 MB), and no task stops at micro-tuning.

## Scope

In: the M61-009 goal table and tiers, the Ultra rule in PLAN, M58-006 marked superseded.
Out: any measurement or code, and any stack change (the 4.0 MB stretch needs a prototype
and the user's sign-off).

## Acceptance

- [x] M61-009 states goal and stretch for idle, total, 200 KB and 1 MB rows, with what each tier costs.
- [x] PLAN carries the numbers and the Ultra rule.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-19 agent: 6.0 MB is the old stretch; it needs the driver's relocations gone, so
  it is no longer reachable by our code alone. 4.0 MB is unproven and gated on a prototype.
  The README must not quote any goal number until a run reaches it.

## Result

Goals raised. Nothing measured or changed.
