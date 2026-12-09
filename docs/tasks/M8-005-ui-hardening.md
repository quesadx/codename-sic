---
id: M8-005
title: Hardening pass over the recent UI changes
phase: M8
status: doing
depends_on: [M8-004]
branch: task/M8-005-ui-hardening
---

## Goal

Audit the M8 UI work for code smells and latent bugs, tighten the shared code
paths without changing the visual design, and leave the quality gate green.

## Context

M8-001 and M8-004 added tabs, context menus, the panel layout and the shell
module split. The split moved ~12k lines mechanically, so duplicated row
builders, index-based dispatch and a few empty-state strings came along. A
separate agent owns visual UI work; this task is behaviour-preserving cleanup
plus small correctness/perf fixes.

## Scope

In:

- Remove duplicate and dead-ish code in the shell modules: palette prompt
  selection, calendar header buttons, day-cell context menus, task/project
  loading views, note-opening paths and pane refresh.
- Replace the double `match` plus `unreachable!()` in the project board.
- Fix small correctness issues found in review (case-insensitive `.md` suffix,
  stale visible shortcut hint, redundant notify, unused parameters).
- Keep every element id, label and rendered layout used by tests and the design.

Out:

- New features, visual redesign, dependency or token changes (the other agent
  owns the look).

## Acceptance criteria

- [ ] No `unreachable!`/`unwrap`/`expect` in shell library code.
- [ ] Palette, calendar and project rendering keep their ids, labels and
      behaviour while sharing one code path per repeated pattern.
- [ ] `nix develop -c cargo test -p app-ui` passes.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-08 agent: branch `task/M8-005-ui-hardening`; baseline `check.sh` green
  before edits; audit of `shell/` under way.
