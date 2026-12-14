---
id: M30-002
title: Crash and data-safety pass
phase: M30
status: todo
depends_on: [M30-006]
branch: ""
---

## Goal

A crash or kill never truncates a file or drops a dirty buffer without a prompt, and a panic leaves a log.

## Context

Preview plan ([plans/preview.md](../plans/preview.md)), Step 2.

## Scope

In: kill mid-save and mid-rename (atomic writes), dirty buffers on quit, a panic hook that writes to the logging dir. Out: crash reporting to any service.

## Acceptance criteria

- [ ] An interrupted save leaves the old or the new file, never a truncated one.
- [ ] A panic leaves a readable log line in the log directory.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
