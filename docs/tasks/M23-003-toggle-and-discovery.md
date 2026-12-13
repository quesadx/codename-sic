---
id: M23-003
title: Task toggle and repository link off the UI thread
phase: M23
status: done
depends_on: [M23-001]
branch: task/M23-003-toggle-and-discovery
---

## Goal

Move the task checkbox read/rewrite/write and the project repository discovery off the UI
thread (`hardening.md`, M23).

## Scope

In: `toggle_task` (`tasks.rs`) and `set_project_repo` (`projects.rs`) through
`spawn_guarded`. Out: `project_marks` in `tree.rs`, which runs inside the synchronous tree
rebuild and would need the rows to land in two passes; its `shortcut:` stands.

## Acceptance criteria

- [x] A toggle while one runs is ignored (`task_toggle_busy`).
- [x] A buffer typed into while a toggle ran keeps its text; the next save conflicts safely.
- [x] "Not a git repository" and the write still report as before.
- [x] Existing tests and `scripts/check.sh` green.

## Result

Done. No new test: the existing toggle and repo-link tests drive the new paths through
`run_until_parked`. Not covered: typing into the note during a running toggle.
