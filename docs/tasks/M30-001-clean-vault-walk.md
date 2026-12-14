---
id: M30-001
title: Clean-vault walk
phase: M30
status: todo
depends_on: [M30-006]
branch: ""
---

## Goal

A fresh empty vault and a copy of a real one survive the first-week path without a dead end.

## Context

Preview plan ([plans/preview.md](../plans/preview.md)), Step 2.

## Scope

In: first run, new note/folder, task capture, event capture, project add, search, rename with links, delete and undo, quit with a dirty tab, in an empty vault and a copy of a real one. File every failure as a task; fix only blockers. Out: new features.

## Acceptance criteria

- [ ] The walk is recorded in the Result (or the Xephyr skip, per AGENTS.md).
- [ ] Every failure is fixed (blocker) or filed as a task.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
