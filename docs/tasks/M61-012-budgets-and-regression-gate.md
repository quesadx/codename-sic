---
id: M61-012
title: Performance budgets and a regression gate
phase: M61
status: todo
depends_on: [M61-001, M61-002, M61-003, M61-004, M61-005, M61-006, M61-007, M61-008, M61-009, M61-010, M61-011]
branch: ""
---

## Goal

The numbers won in M61 stay won: each headline metric has a written budget, and a script
fails when a change breaks it.

## Context

`scripts/perf.sh`, `scripts/check.sh`, `docs/PERFORMANCE.md`, the budgets set in M61-001 to M61-011.

## Scope

In:

- `docs/PERFORMANCE.md` gains a Budgets table: metric, budget, how measured, current value.
- A script that runs the cheap, stable probes (headless frame and keystroke times, data
  benchmarks, wasm bundle size) and fails over budget with a margin for noise; wired into
  `check.sh` only for checks that are stable on a shared runner, the rest documented as a
  manual pre-release step.
- The release task template asks for the budgets to be re-measured.

Out: any optimisation; CI services or telemetry.

## Acceptance criteria

- [ ] Budgets table exists and every number in it has a run behind it.
- [ ] A deliberate regression makes the script fail (recorded in the log).
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

## Log

## Result
