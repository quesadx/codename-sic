---
id: M32-002
title: RAM diet, run 2 - memory in use, not only idle
phase: M32
status: doing
depends_on: [M32-001]
branch: task/M32-002-ram-diet
---

## Goal

Re-measure ksic's memory on the real GPU, idle and while in use (opening notes, closing
tabs, switching views), and remove what grows without need, without costing speed.

## Context

[RAM.md](../RAM.md) Run 1, [D-0050](../decisions/0050-ram-diet.md),
[PERFORMANCE.md](../PERFORMANCE.md) Run 5.

## Scope

In:

- Idle and in-use `RssAnon`, heap attribution, GPU memory.
- Allocator behavior, packaging-level settings.

Out:

- New vendored crates or other stack changes without the user's sign-off.

## Acceptance criteria

- [ ] Run 2 in `RAM.md`, with each change measured before and after.
- [ ] README Performance table matches the new numbers.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
nix build .#   # the wrapper sets MALLOC_ARENA_MAX
```

## Log

- 2026-12-14 agent: started; branch created.

## Result
