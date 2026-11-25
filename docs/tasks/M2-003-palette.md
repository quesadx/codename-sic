---
id: M2-003
title: Quick switcher and command palette
phase: M2
status: done
depends_on: [M2-002]
branch: "task/M2-003-palette"
---

## Goal

Keyboard-first navigation: one overlay that fuzzy-finds notes and runs a small command
set. This is the app's main jump path until the editor exists.

## Context

- Stack §3 (`gpui-component` command palette), §5 (`nucleo-matcher`).
- `gpui-component`'s `command::Command` filters by case-insensitive substring; notes need
  fuzzy ranking, so `nucleo-matcher` scores the note mode.
- Default keybindings are hard-coded here; user overrides arrive with M2-008.

## Scope

In:

- One overlay with two modes: notes (default `ctrl-p`) and commands (default
  `ctrl-shift-p`), opened and closed from any focus.
- Note mode: fuzzy match on the vault-relative path via `nucleo-matcher`, ranked results,
  up/down/Enter/Escape, selecting a note updates the sidebar selection.
- Command mode: a fixed list of real commands only — reload notes, switch to note mode,
  quit. Enter runs the command; no placeholder commands.
- Reuse `gpui_component::command` for the overlay list/input if it fits; otherwise document
  why not and keep the replacement small.
- A decision record for `nucleo-matcher` (new dependency) and the default keymap.
- Headless tests: `hme` ranks `Home.md` above unrelated paths, Enter selects it, Escape
  closes, and the command set executes reload/quit actions through callbacks.

Out:

- User-editable keymaps or settings (M2-008), arbitrary command registration, previews.
- Index/FTS search and scope prefixes.

## Acceptance criteria

- [x] `ctrl-p` opens the note switcher, typing filters live and Enter selects the note.
- [x] `ctrl-shift-p` opens the command palette; reload and quit work from the keyboard.
- [x] `nucleo-matcher` is the only new external dependency and passes `cargo deny`.
- [x] Headless tests cover matching order, confirm, cancel and command dispatch.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the typed queries and the observed ranked rows in the log.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.
- 2026-11-25 agent: branch `task/M2-003-palette`; started.
- 2026-11-25 agent: added `nucleo-matcher` 0.3.1 to `app-ui` (the only new
  dependency), with an MPL-2.0 exception in `deny.toml` and D-0011 for the matcher,
  licence and default keymap. `Shell` now owns an optional palette that reuses
  `gpui_component::command` for the input, list, selection and scrolling. Note mode runs
  it with `filterable(false)`; `on_query` re-ranks the vault paths with
  `Pattern::parse(..., CaseMatching::Smart, Normalization::Smart)` and
  `Config::DEFAULT.match_paths()`, sorted by score then path. Command mode keeps three
  fixed entries: reload notes, switch to note mode, quit. `ctrl-p`, `ctrl-shift-p` and
  Enter select/run; reload re-walks the vault and keeps the selected path when it still
  exists, and quit closes the overlay and calls `cx.quit()`. `DismissPalette` is bound
  to Escape in the `Command` context after `gpui_kit::init`, so Escape closes on the
  first press even with a query, instead of the component's clear-then-cancel. Closing
  restores focus to the shell, so sidebar keys keep working.
- 2026-11-25 agent: `cargo test -p app-ui` passes 10/10, including
  `palette_ranks_hme_and_enter_selects_the_note` (fixture `Home.md`, `ahme.md`,
  `zeta.md`; typing `hme` yields `Home.md` then `ahme.md`, Enter selects `Home.md`),
  `escape_closes_the_palette_before_clearing_the_query`,
  `command_palette_reloads_notes`, and `command_palette_switches_mode_and_quits`.
- 2026-11-25 agent: X11 run against `/tmp/sic-fixture` (which held `Home.md`,
  `ahme.md`, `alpha.md`, `folder/beta.md`, `zeta.md`): `ctrl-p` + typed `hme` showed
  exactly `Home.md` and `ahme.md`, with `Home.md` highlighted; Enter closed the overlay
  and left `Home.md` selected. Repeating with a non-empty query, Escape closed the
  overlay and returned focus to the shell. `ctrl-shift-p` showed `Reload notes`,
  `Switch to note mode`, `Quit`; adding `reloaded.md` outside the app and pressing Enter
  on Reload closed the palette and the status bar changed to `sic-fixture · 6 notes`.
  Down, Down, Enter on Quit exited the process. Screenshots are under `/tmp`:
  `sic-m2-003-initial.png`, `sic-m2-003-hme2.png`, `sic-m2-003-enter.png`,
  `sic-m2-003-escape.png`, `sic-m2-003-commands.png`, `sic-m2-003-reload.png`.
- 2026-11-25 agent: `./scripts/check.sh` passes (fmt, clippy, nextest, doctests,
  machete, deny with the new MPL exception, audit, dependency policy).

## Result

The app now has one keyboard-first overlay: `ctrl-p` fuzzy-finds vault-relative note
paths with `nucleo-matcher` and Enter moves the sidebar selection; `ctrl-shift-p` runs
reload, switch-to-note-mode and quit. It reuses `gpui_component::command` and adds only
`nucleo-matcher` 0.3.1, recorded with its MPL-2.0 exception in D-0011. Escape closes on
the first press, and closing returns focus to the shell. Ranking reads the note list
already in memory, not the index. Follow-ups: M2-004 shows the selected note, M2-008
moves the hard-coded keys and command list into settings.
