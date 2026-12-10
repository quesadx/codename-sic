---
id: M8-019
title: Remove the duplicate new-note button from the tab strip
phase: M8
status: doing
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

- [ ] The tab strip has no "+" button; only the mode toggle remains at its end.
- [ ] The rail's New note cell still opens the same prompt.
- [ ] `nix develop -c cargo test -p app-ui --lib` and `nix develop -c ./scripts/check.sh`
      pass.
- [ ] X11 evidence: the tab strip has no "+", and the rail's New note cell still opens
      the prompt.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-019-remove-tab-new-note` off `main` (`1a66789`).
