---
id: M9-006
title: Trim readable-width side padding
phase: M9
status: done
depends_on: [M9-005]
branch: task/M9-006-readable-padding
---

## Goal

Cut the readable-width page's left and right padding by about 20% so the centered
column reads wider without losing its margins.

## Context

M9-005 centers Live, Source and Reading in a 42rem column with `px_8` (2rem / 32px) of
side padding. The user asked for roughly 20% less on each side.

## Scope

In:

- Use `1.6rem` (25.6px) of side padding in the readable-width editor and reading
  branches; keep the 42rem measure and the full-width `px_3` layout unchanged.
- Run the app-ui tests and the full gate; record a screenshot.

Out:

- Changing the readable measure, the full-width layout, or any other spacing.

## Acceptance criteria

- [x] Readable width uses 1.6rem side padding in Live, Source and Reading.
- [x] Full-width mode keeps its current padding.
- [x] `cargo test -p app-ui` and `./scripts/check.sh` pass.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: cut as the padding follow-up to M9-005.
- 2026-12-11 verification: both readable branches now use `1.6rem` (25.6px) instead of
  `px_8` (32px), a 20% cut; the full-width `px_3` branch is untouched. `cargo test -p
  app-ui` 277 passed and `./scripts/check.sh` is green. X11 on `:138`:
  `/tmp/opencode/sic-m9-006-padding.png`.

## Result

Done. The readable-width column keeps its 42rem measure but uses 1.6rem side padding in
Live, Source and Reading, 20% under the previous 2rem. Full-width mode is unchanged.
Verification: app-ui 277 passed, `./scripts/check.sh` green, screenshot
`/tmp/opencode/sic-m9-006-padding.png`.
