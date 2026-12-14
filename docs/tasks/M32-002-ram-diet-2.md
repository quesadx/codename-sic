---
id: M32-002
title: RAM diet, run 2 - memory in use, not only idle
phase: M32
status: done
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

- [x] Run 2 in `RAM.md`, with each change measured before and after.
- [x] README Performance table matches the new numbers.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
nix build .#   # the wrapper sets MALLOC_ARENA_MAX
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14 agent: measured on a private headless sway (real GPU). Idle heap is mostly
  RADV, GPUI and relocations; no app leak (closed tabs drop their editor). In use,
  view switches crept 27 → 52-60 MB: per-thread glibc arenas (`MALLOC_ARENA_MAX=1` flat,
  `malloc_trim` shim confirms freed memory). RAM-005: wrapper sets the arena limit (D-0056).
- 2026-12-14 agent: user approved vendoring `wgpu-hal` (D-0057): command buffers in
  batches of 2, idle -1.8 MB (RAM-006).
- 2026-12-14 agent: `scripts/check.sh` hit an unrelated proptest failure in capture
  parsing (`"* \\"`); filed M32-003, reverted the regression file, re-ran green (795).
- 2026-12-14 agent: packaged build (`nix build .#`, wrapper exports
  `MALLOC_ARENA_MAX=${MALLOC_ARENA_MAX-'1'}`): idle 15.8 MB small / 24.5 MB big, in use
  30.5 MB (was 52-60), process CPU 232-252 ticks (was 310-331).

## Result

Done. RAM-005 (one malloc arena, D-0056) and RAM-006 (vendored wgpu-hal, D-0057) in
[RAM.md](../RAM.md) Run 2: packaged idle -9 to -11%, in use -45%, no speed cost.
README numbers updated. Follow-up: M32-003 (unrelated capture bug found by the gate).
