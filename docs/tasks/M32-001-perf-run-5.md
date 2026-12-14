---
id: M32-001
title: Performance run 5 - frame cost and startup
phase: M32
status: doing
depends_on: []
branch: task/M32-001-perf-run-5
---

## Goal

Re-measure ksic after M9-M31 (zorite editor, garden, smooth scrolling) and remove the
measured causes of slow opening and uneven frames. Every change is measured before and
after and logged in `docs/PERFORMANCE.md` as Run 5.

## Context

[PERFORMANCE.md](../PERFORMANCE.md) Runs 1-4, [RAM.md](../RAM.md), D-0050.

## Scope

In:

- Startup work on the UI thread before the first frame.
- Per-frame work in `Shell::render` and in animation frames (smooth wheel, sidebar).

Out:

- Changes to the pinned `zorite-editor` or `gpui-kit`.
- Behavior or visual changes.

## Acceptance criteria

- [ ] Run 5 baseline measured and logged.
- [ ] Each kept change has a before/after number; rejected ideas are listed.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.

## Result
