---
id: M8-014
title: Snappy interactions
phase: M8
status: done
depends_on: []
branch: task/M8-014-snappy-interactions
---

## Goal

Make hover feedback, the quick switcher/prompts and search feel immediate, without
adding motion or changing the visual design.

## Context

- The quick switcher hands the command list every vault path. The kit's `CommandState`
  lays out every row before the first paint, so a 5,000-note vault measured 338 ms for
  the first palette frame in release and 186 ms for the frame after typing one letter.
- Tooltips used the kit's 500 ms default show delay; the rail overrode it to 350 ms.
  Both read as a stall next to the instant hover fills.
- Search waits 120 ms after a keystroke before querying the index.

## Scope

In: `app-ui/src/shell/mod.rs`, `app-ui/src/shell/palette.rs`,
`app-ui/src/shell/sidebar.rs`, `app-ui/src/shell/tests.rs`, `PERFORMANCE.md`, this task
file.

Out: context-menu construction (owned by the pinned `gpui-kit`); animations; new
palette features; index or watcher work.

## Acceptance criteria

- [x] The quick switcher ranks every note but hands the command list at most 100 rows;
      typing still finds a note beyond the first slice.
- [x] Opening the quick switcher over the 5,000-note fixture takes under 20 ms for the
      first release frame (was 338 ms); the frame after a keystroke is under 10 ms
      (was 186 ms).
- [x] Tooltips show after 150 ms for every component; the rail override is gone.
- [x] Search query debounce is 50 ms.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
      pass.
- [x] X11 run confirms the palette opens, filters and closes normally and a rail
      tooltip appears.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-014-snappy-interactions`.
- 2026-12-09 agent: release probe over `/tmp/sic-bench/vault` (5,000 notes) measured
  palette open first frame 337.9 ms and the frame after ranking `"n"` 185.9 ms before
  the change. `PALETTE_ROWS = 100` caps the display slice while `rank_notes` still
  ranks the full vault: after, 10.0 ms open and 6.4 ms ranked frame. Context-menu
  opening stays with the kit (it builds the menu one frame later); no app-side delay
  was found.
- 2026-12-09 agent: installed `TooltipDefaults` with a 150 ms show delay in
  `shell::init` and removed the rail's 350 ms override. Lowered `SEARCH_DEBOUNCE` from
  120 ms to 50 ms.
- 2026-12-09 agent: tests: new `quick_switcher_caps_its_rows_without_stopping_search`;
  `cargo test -p app-ui` 152 passed. `scripts/check.sh` green.
- 2026-12-09 agent: X11 release run over the 5,000-note vault: "Go to note" opened the
  palette, typed text filtered to "No results found." and Escape closed it; hovering
  the Tasks rail cell showed its tooltip. Evidence:
  `/tmp/opencode/sic-new-palette2.png`, `/tmp/opencode/sic-new-tooltip2.png`.

## Result

Done. The quick switcher now caps the displayed slice at 100 paths while `rank_notes`
still ranks the whole vault, so the kit's eager row measurement no longer stalls the
palette: the first release frame over 5,000 notes went from 337.9 ms to 10.0 ms and the
frame after one ranked query from 185.9 ms to 6.4 ms. Tooltips use one 150 ms show delay
(the rail's 350 ms override is gone) and the search debounce is 50 ms. Context menus
keep the pinned kit's one-frame deferred build; there is no app-side delay to remove.
