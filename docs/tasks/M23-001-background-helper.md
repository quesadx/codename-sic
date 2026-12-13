---
id: M23-001
title: Off-UI-thread helper
phase: M23
status: done
depends_on: []
branch: task/M23-001-background-helper
---

## Goal

One reusable "background read, then apply on the UI thread unless stale" helper for the
`shortcut: runs on the UI thread` sites (`hardening.md`, M23).

## Scope

In: `Shell::spawn_guarded` in `app-ui/src/shell/background.rs`, applied to the project hub
README read. Out: the other sites (M23-002 to M23-004).

## Acceptance criteria

- [x] `spawn_guarded(window, cx, work, current, apply)`; `apply` runs only if `current`
      still holds after the work.
- [x] The hub README read uses it with a generation counter (`hub_readme_id`).
- [x] `scripts/check.sh` green.

## Log

- 2026-12-13 agent: the tab replace read (`tabs.rs` `load_replace`) stays synchronous on
  purpose. Its point is a no-flash swap (M8-021); an async version would have to keep the
  old path under the old body until the read lands, or a keystroke in that window is lost.
  Its `shortcut:` comment stands (~20 µs local read).

## Result

Done. Test: `a_stale_background_result_is_dropped`.
