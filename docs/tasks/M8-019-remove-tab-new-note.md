---
id: M8-019
title: Remove the duplicate new-note button from the tab strip
phase: M8
status: done
depends_on: []
branch: task/M8-019-remove-tab-new-note
---

## Goal

The note tab strip ends with a "+" New note button, but the window-edge rail already has
a New note cell at the bottom. Remove the tab-strip duplicate so there is one create
affordance.

## Context

- M8-006 added the tab-strip button to fix "the tab strip has no new-tab affordance".
- The rail (M8-010) ends with `rail-new-note`, which opens the same
  `PaletteMode::NewNote` prompt through `open_entry_prompt`; `new_note_prompt` is that
  same call with no target.
- Tests `closing_the_last_tab_offers_a_new_note` and
  `top_bar_and_tab_strip_open_the_note_prompts` reference the `new-tab` id.

## Scope

In: `app-ui/src/shell/tabs.rs`, `app-ui/src/shell/tests.rs`, this task file.

Out: the rail's New note cell, the empty-content action, the palette, keybindings.

## Acceptance criteria

- [x] The tab strip has no "+" button; only the mode toggle remains at its end.
- [x] The rail's New note cell still opens the same prompt.
- [x] `nix develop -c cargo test -p app-ui --lib` and `nix develop -c ./scripts/check.sh`
      pass.
- [x] X11 evidence: the tab strip has no "+", and the rail's New note cell still opens
      the prompt.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-019-remove-tab-new-note` off `main` (`1a66789`).
- 2026-12-09 agent: `tabs.rs` no longer builds the `new-tab` button or its suffix; the
  suffix now only carries the Raw/Preview toggle, and it is skipped when there is no
  note. `closing_the_last_tab_offers_a_new_note` asserts `new-tab` is gone, and
  `top_bar_and_tab_strip_open_the_note_prompts` became
  `top_bar_and_sidebar_rail_open_the_note_prompts`, clicking `rail-new-note-button`
  instead.
- 2026-12-09 agent: `cargo test -p app-ui --lib`: 194 passed.
- 2026-12-09 agent: X11 evidence under the session's XWayland (`DISPLAY=:0`,
  `env -u WAYLAND_DISPLAY`), vault `/tmp/opencode/sic-m8-019-vault`:
  `/tmp/opencode/sic-m8-019-run/tabstrip-no-plus.png` shows the strip ending in the
  menu chevron and `Raw` with no "+", and the rail's "+" still at the bottom left.
  XWayland ignored synthetic pointer motion (the click landed on the editor), so the
  rail's prompt is evidenced by the updated test rather than a click screenshot.
- 2026-12-09 agent: `./scripts/check.sh` green (fmt, clippy, nextest, doctests,
  machete, deny, audit, board, dependency policy).

## Result

Done. The tab strip now ends with the strip menu and the Raw/Preview toggle; the "+"
New note button is gone, leaving the rail's bottom-left New note cell as the one create
affordance. Starting a note from that cell is covered by
`top_bar_and_sidebar_rail_open_the_note_prompts`, which clicks `rail-new-note-button` and
asserts the `NewNote` palette; `closing_the_last_tab_offers_a_new_note` now asserts the
`new-tab` id is absent.
