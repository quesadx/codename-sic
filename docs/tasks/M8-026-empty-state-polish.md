---
id: M8-026
title: Empty calendar and search-result polish
phase: M8
status: done
depends_on: []
branch: task/M8-026-empty-state-polish
---

## Goal

The empty calendar uses the shared content-empty pattern instead of its own copy, and
long search-result titles, paths and snippets truncate on the palette measure instead of
clipping at its edge.

## Context

- `centered_hint_message` already carries the no-note and garden empty states with ghost
  small actions; the calendar was the one hand-rolled copy, bordered and plus-iconed.
- The search palette drew result lines without a measure, so a long path or snippet ran
  into the palette border.

## Scope

In: `app-ui/src/shell/calendar.rs`, `app-ui/src/shell/palette.rs`, this task file.

Out: empty-state copy, action weight elsewhere, the calendar sidebar's own no-events
line, the palette's width.

## Acceptance criteria

- [x] The empty calendar renders through `centered_hint_message` with a ghost small New
      event, keeping `calendar-empty-new` as its id.
- [x] Search-result title, path and snippet each truncate with an ellipsis inside the
      palette.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
      pass.
- [x] Xephyr evidence at 1200×800 and 640×480 recorded.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M8-026-empty-state-polish`. `impeccable polish` pass
  over the surfaces under Xephyr; found the calendar's one-off empty state and the
  untruncated search lines, nothing else off the written design.
- 2026-12-11 agent: replaced the calendar's own layout with `centered_hint_message`
  (30 lines removed); added `w_full`/`min_w_0`/`truncate` to the three search lines.
- 2026-12-11 agent: `cargo test -p app-ui` 286 passed; `nix develop -c
  ./scripts/check.sh` green; Xephyr shots show the empty calendar at 1200 and 640.

## Result

The empty calendar now reads like every other content empty state: muted hint, ghost
**New event**, centred, wrapping at the 640 minimum. Search results keep each of their
three lines on the palette measure. No copy or behaviour changed.
