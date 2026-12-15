---
id: M36-004
title: An example vault to try every feature on
phase: M36
status: done
depends_on: [M36-003]
branch: task/M36-003-garden-world-polish
---

## Goal

`examples/vault` is a complete pretend vault, so every surface (Garden, Tasks, Calendar,
Projects, math, drawings, daily notes, templates, search) can be tried with real data.

## Scope

In: `examples/` only (the vault, `age-vault.sh`, `README.md`).

Out: tests that read the vault, CI use, generated content on every run.

## Acceptance criteria

- [x] Many folders, linked notes, tags, frontmatter, callouts, tables, math, code.
- [x] Old notes and resting folders for the Garden (git keeps no mtimes, so
      `age-vault.sh` back-dates them).
- [x] Tasks in every syntax ksic reads: overdue, today, upcoming, undated, done.
- [x] Calendar events (recurring, all-day, multi-day, yearly, alarms, project links).
- [x] Projects registry, templates, daily notes, a drawing embedded in a note.
- [x] `./scripts/check.sh` passes.

## Verification

Aged a copy, opened it under Xephyr: no warnings; Garden (150 plants), Tasks (58 open),
Calendar (16 events), Projects (10), a math note and the embedded drawing all render.

## Log

- 2026-12-15 agent: vault written by a throwaway generator (not kept: the files are the
  source of truth).

## Result

150 notes, 36 folders, 16 events, 10 registered projects. Limit: task and event dates are
fixed around 2026-12-15, so tasks go overdue and weekly lectures end in December as time
passes; shortcut: regenerate or edit dates by hand, upgrade when the vault needs to stay
current by itself (a relative-date generator).
