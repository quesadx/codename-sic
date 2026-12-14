---
id: M32-001
title: Performance run 5 - frame cost and startup
phase: M32
status: done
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

- [x] Run 5 baseline measured and logged.
- [x] Each kept change has a before/after number; rejected ideas are listed.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14 agent: baseline under Xephyr on a 5,000-note vault with a git repo: idle
  CPU about 85% of a core, all in the watcher thread and the UI thread. `inotifywait`
  showed about 800 directory opens per second: read events fed the watcher's rescan
  loop. Fixed by skipping `Access` events (PERF-010): 425 → 3 ticks per 5 s.
- 2026-12-14 agent: `Shell::new` timing marks: 121 ms, 97 ms of it arming the watcher.
  Moved to a background task (PERF-011): first render 370 → 275 ms.
- 2026-12-14 agent: release frame probe: the shell's per-frame text scans are 0.4 ms at
  200 KB (left as is); frames are zorite layout (7.4 ms at 200 KB); outline rows cost
  about 11 µs each. Both go to the backlog. `scripts/check.sh` green, 795 tests.

## Result

Done. PERF-010 and PERF-011 in [PERFORMANCE.md](../PERFORMANCE.md) Run 5: the app no
longer loops on its own reads while idle (85% of a core → under 1%, about 29 MB less
`RssAnon` under llvmpipe), and the first frame comes about 95 ms sooner on a 5,000-note
vault. Follow-ups are measured backlog items in PERFORMANCE.md (outline virtualization,
zorite layout for large notes, `external_change` walk off the UI thread); none is
scheduled.
