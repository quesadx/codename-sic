---
id: M10-006
title: Docs, release note and cleanup
phase: M10
status: doing
depends_on: [M10-001, M10-002a, M10-002b, M10-003, M10-004, M10-005, M10-007]
branch: task/M10-006-docs-release
---

## Goal

The durable docs match the shipped folder-project model, M5-004/M5-005 are marked
superseded, dead project/forge code and tests are gone, and the release note lists the
breaking changes. `docs/PLAN.md` records M10 and the release gate.

## Context

- The tasks/projects plan sequences M10 before the first release and M9 after it.
- M10-001..005 and M10-007 ship the model; this task removes what the code no longer
  uses and makes PRODUCT, DESIGN, PLAN, AGENTS and the stack consistent.
- The docs tasks require `/graphify . --update` before the Result is written (AGENTS).

## Scope

In: `docs/PRODUCT.md`, `docs/DESIGN.md`, `docs/PLAN.md`, `AGENTS.md`,
`stack_revision_2.md` §7/§8 and crate map, `docs/tasks/M5-004*`, `docs/tasks/M5-005*`,
`docs/decisions/*` status lines, the release note file, this task file.

Out: new product features, remote-sync reinstatement, M9 work.

## Acceptance criteria

- [ ] PRODUCT describes notes, tasks, agenda, calendar, folder projects and one repo
      status line; no milestone, board, timeline, follow-up or project status promise.
- [ ] PLAN has an M10 section, moves M9 after the release, and records the release gate;
      AGENTS and stack §7/§8 match the remaining crates and dependencies.
- [ ] M5-004 and M5-005 are marked superseded with a pointer to M10.
- [ ] No dead project/forge/`octocrab` code or tests remain; the dependency tree has no
      follow-up-only crates.
- [ ] The release note lists folder projects, the removed tracker features and the
      `project:`/`repo:`/`follow-up:` view change.
- [ ] `/graphify . --update` runs; `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
graphify . --update
```

## Log

- 2026-12-10 agent: cut from the tasks/projects plan; branch pending.

## Result
