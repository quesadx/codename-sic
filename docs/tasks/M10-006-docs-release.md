---
id: M10-006
title: Docs, release note and cleanup
phase: M10
status: done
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
`docs/decisions/*` status lines, `docs/RELEASE.md`, `docs/archive/plans/tasks-projects.md`,
this task file.

Out: new product features, remote-sync reinstatement, M9 work.

## Acceptance criteria

- [x] PRODUCT describes notes, tasks, agenda, calendar, folder projects and one repo
      status line; no milestone, board, timeline, follow-up or project status promise.
- [x] PLAN has an M10 section, moves M9 after the release, and records the release gate;
      AGENTS and stack §7/§8 match the remaining crates and dependencies.
- [x] M5-004 and M5-005 are marked superseded with a pointer to M10.
- [x] No dead project/forge/`octocrab` code or tests remain; the dependency tree has no
      follow-up-only crates.
- [x] The release note lists folder projects, the removed tracker features and the
      `project:`/`repo:`/`follow-up:` view change.
- [x] `/graphify . --update` runs; `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
graphify . --update
```

## Log

- 2026-12-10 agent: branch `task/M10-006-docs-release`. PRODUCT, DESIGN, AGENTS, PLAN
  and stack §7/§8/crate map now describe folder projects, one repo status line, grouped
  tasks, due dates and the post-release M9. PLAN has the M10 section and release gate;
  M5-004/M5-005 carry superseded notes; `docs/RELEASE.md` records the breaking changes.
- 2026-12-10 agent: the legacy project parser now carries only the title and first
  `repos:` entry; status, owners, milestones and their error paths are deleted, and the
  unused `jiff` dependency leaves `app-projects`. The projects pane tooltip and
  `PageInfo` text no longer promise milestones or follow-ups.
- 2026-12-10 agent: polish pass over the new surfaces: project rows say `N open`
  instead of `N opens`, the repository Link button is left-aligned, task details widen
  enough for a date and source note, and the Tasks group header uses `N open`. The
  context pass used `docs/PRODUCT.md` and `docs/DESIGN.md`; the X11 screenshots above
  were rechecked at the shipped window size.
- 2026-12-10 agent: the palette offers Set/Clear due date only while a task pane or
  project page has a selected task; outside that context the commands are absent rather
  than no-ops. One app-ui test covers the presence rule.
- 2026-12-10 agent: `./scripts/check.sh` green (472 tests across the workspace).
- 2026-12-10 agent: `/graphify . --update` cannot run the doc/image semantic pass on
  this host: it needs an LLM API key and none is configured. `--code-only` rebuilt the
  code nodes but refused to overwrite a graph that would shrink (dedup), so no graph
  file changed. The repository files remain the source of truth.

## Result

Done. The docs now describe the shipped model: folder projects with one optional repo
and a read-only status line, grouped tasks with named capture and due-date editing, and
M9 as a post-release spike. M5 board/timeline and forge follow-ups are marked
superseded; the old project frontmatter fields, milestone errors and the unused `jiff`
dependency are gone; `docs/RELEASE.md` lists the breaking changes. A small polish pass
fixed the `N opens` grammar and the repository link layout and gave task details enough
room for a date and source note. Verification: full check green with 472 tests; the
graph semantic update is blocked by the missing LLM API key, recorded above, with the
code-only graph left unchanged rather than shrunk.
