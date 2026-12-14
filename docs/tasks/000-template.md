---
id: M0-000
title: Task title
phase: M0
status: todo
depends_on: []
branch: ""
---

## Goal

The outcome in one paragraph. What is true after this task that was not before.

## Context

Links to ARCHITECTURE sections, decisions and related tasks. Read only these.

## Scope

In:

- ...

Out:

- ...

## Acceptance criteria

- [ ] ...
- [ ] `./scripts/check.sh` passes.

## Verification

Exact commands and what to record in the log. UI tasks: how the app was launched and
what was observed.

```
nix develop -c cargo test --workspace
```

## Log

- YYYY-MM-DD agent: started; branch created.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
