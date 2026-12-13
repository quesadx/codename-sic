---
id: M22-006
title: Retry on every load error and a documented state standard
phase: M22
status: done
depends_on: [M22-005]
branch: task/M22-006-retry-and-state-standard
---

## Goal

Make "an error offers Retry" true everywhere, and write the loading/empty/error contract
per surface into `docs/DESIGN.md` so a new surface has a checklist to follow.

## Scope

In: `app-ui/src/shell/{content,home,editor}.rs`, their tests, `docs/DESIGN.md`, this file.

Out: restyling. A code audit found no drift: no raw sizes outside zero offsets and window
bounds, no bold or hex colours outside the theme, and every view already uses
`centered_message`, `centered_hint_message`, `empty_state_hint`, `view_error` or
`sidebar_error`.

## Acceptance criteria

- [x] A note that fails to read shows `Retry`; a second failure shows the error again,
      success opens the editor.
- [x] Home's Today shows a Retry on a task load error instead of bare danger text.
- [x] DESIGN.md has the per-surface state table and says what a failed retry does.
- [x] `cargo test -p app-ui --lib` (374) and `scripts/check.sh` green.

## Log

- 2026-12-13 agent: the two gaps were Home Today and the note body, the only error
  states without a recovery action.

## Result

Done. Tests: `a_task_load_error_on_home_offers_retry`,
`a_failed_note_read_offers_retry_until_the_file_is_back`. No Xephyr walk this round, and
`/graphify . --update` not run after the doc edit.
