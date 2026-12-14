---
id: M28-002
title: Backlinks panel refresh after a cold-start note
phase: M28
status: done
depends_on: []
branch: "task/M28-002-backlinks-refresh"
---

## Goal

Make the Backlinks panel show the note's links whenever a note tab becomes active,
including a note opened from a view tab on a cold start.

## Context

Seen once while walking the Garden (M28-001): the app had just started, the right panel
was open on Backlinks, and ctrl-clicking a plant opened `Ideas.md` in a new tab. The
panel kept the `set_vault` empty state (`No backlinks`) until the Backlinks tab was
clicked, which loaded the 10 expected notes. The same ctrl-click after that step showed
`Welcome` for `Inbox.md` immediately, and the existing test
`the_panel_lists_backlinks_and_opens_one` passes, so the miss is in the
`index_ready` timing: `refresh_links_if_visible` returns without a retry while the
vault-open rescan is still running, and the rescan callback only reloads when the
panel is visible at that moment.

## Scope

In: `app-ui/src/shell/{sidebar,panel,palette}.rs` — retry the backlink load when the
note changes after the index settles, instead of only on the rescan callback.

Out: the backlink query (`app-core`), the panel's tabs, and the index's rebuild rules.

## Acceptance

- [x] Opening a note tab whose backlinks are visible loads them without a second
      click on the Backlinks tab, whether or not the index was ready when it opened.
- [x] A UI test covers the note-opened-before-the-index-is-ready path.
- [x] `nix develop -c ./scripts/check.sh` green.

## Verification

```
nix develop -c cargo test -p app-ui backlink
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent (M28-001): observed, not reproduced under controlled input; filed
  with the timeline above.
- 2026-12-14 agent: started on `task/M28-002-backlinks-refresh` (branched from the
  M29-006 tip).
- 2026-12-14: cause, narrower than the timeline guessed: on a cold start with a view tab
  in front nothing starts the index rescan (only the panel toggle, the Backlinks tab,
  search, a save or a vault switch do). A note then opened in a new tab ran
  `refresh_links_if_visible`, which returned while `index_ready` was false, so no
  rescan ever ran and the panel kept the `set_vault` empty list. The fix routes it
  through `load_panel_backlinks`: load when ready, else show Loading and start the
  rescan, whose callback loads the then-active note. An in-flight rescan is not
  restarted (`rescan_index` returns early) and its callback picks the note up.
- 2026-12-14: test `a_note_opened_before_the_index_is_ready_loads_its_backlinks`
  (panel open on Backlinks, Home in front, index not built, `open_note` in a new tab):
  failed before the fix on `panel-empty`, passes after. `cargo nextest run -p app-ui`
  419/419; `CARGO_BUILD_JOBS=4 nix develop -c ./scripts/check.sh`: all checks passed,
  767 tests. Xephyr walk skipped at the coordinator's request.

## Result

Done. A note opened before the index is ready builds it and shows its backlinks without
a click on the Backlinks tab. One change in `app-ui/src/shell/sidebar.rs`; panel.rs and
palette.rs needed none.

