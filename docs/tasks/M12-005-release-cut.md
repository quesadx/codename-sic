---
id: M12-005
title: Release cuts name the course workspace
phase: M12
status: done
depends_on: [M12-003]
branch: task/M12-005-release-cut
---

## Goal

Add M12 to the v1.0 release cut in the plan and product docs, so the release-facing copy
matches the done phase and the core loop that already names linked events.

## Context

- The M12 gate is met and PRODUCT's core loop and positioning describe linked events,
  the link-only repository row and the course workspace.
- Both release cut lists still say `v1.0 = M7 + M10 + M11`, which omits the phase that
  delivers exactly those claims.

## Scope

In: `docs/PLAN.md`, `docs/PRODUCT.md`, this task file.

Out: code, new scope, release dates.

## Acceptance criteria

- [x] PLAN's release line includes M12 and names the course workspace.
- [x] PRODUCT's v1.0 cut includes M12 and the linked-event surface.
- [x] No other release claim changes; `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: task cut from the M12 audit; branch off `main` (`cbe269f`).
- 2026-12-10 agent: PLAN v1.0 is now M7 + M10 + M11 + M12 with the course workspace;
  PRODUCT's v1.0 cut names the M12 linked-event surface. M8 and M9 remain post-v1.
- 2026-12-10 agent: full check green (501 tests, 3 skipped).

## Result

Done. Both v1.0 release cuts now include M12 and the course workspace, matching the done
phase and the core loop that already names linked events and the link-only repository row.
