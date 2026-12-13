---
id: M22-003
title: View-tab loading, empty and error states
phase: M22
status: done
depends_on: [M22-002]
branch: main
---

## Goal

Every view tab (Tasks, Projects, Garden, Calendar) shows its loading, empty and error
states the same way, from one set of helpers.

## Scope

In: `app-ui/src/shell/{format,tasks_view,projects,garden,calendar,panel,tree,status_bar}.rs`,
`docs/DESIGN.md`, this task file.

Out: header control gaps (Tasks 4px, others 8px; deliberate for grouped toggles).

## Acceptance criteria

- [x] `empty_state_hint` is the one empty-state helper; Tasks, panel, Projects and tree use it.
- [x] `view_error` (centred danger message, Retry) serves Tasks, Projects, Garden and
      Calendar; the calendar's bespoke body is gone.
- [x] Tasks, Projects and Garden centre loading, empty and error; the sidebar tree and side
      panel stay top-left (rule recorded in `docs/DESIGN.md`).
- [x] Empty Tasks vault offers Capture; Projects header wraps instead of clipping; all
      four view headers keep their 32px height.
- [x] Status bar caret column is safe when the caret falls mid-character.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-13 agent: consolidated three UI passes into one checkpoint committed to main at
  the user's request. Calendar retry id is now `calendar-error-retry` (no test used the
  old `calendar-retry`).

## Result

Done. No UI screenshots: the Xephyr recipe was not run, so the layouts are covered by the
`app-ui` tests only. `docs/PRODUCT.md`'s platform line is left as `desktop (...)`; the
impeccable skill only knows `web|ios|android|adaptive`, and none describes this app.
