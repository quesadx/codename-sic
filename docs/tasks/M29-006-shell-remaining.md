---
id: M29-006
title: Palette key hints, window size, full screen and settings warnings
phase: M29
status: done
depends_on: []
branch: "task/M29-006-shell-remaining"
---

## Goal

The rest of the audit's shell items: shortcuts are discoverable, the window comes back
where it was, and mistakes in settings and keymap files are reported.

## Context

Split from M29-005. D-0013 (settings), D-0046 (project registry).

## Scope

In:

- Palette rows show their key binding (gpui-kit `CommandItem` hint, else secondary text).
- Window size and position persist in the state directory and restore when they fit a
  display; F11 and View › Full screen.
- Settings and keymap mistakes (wrong value types, unknown keys or actions, a failed theme
  save) reach `Config::warnings` and the existing toast; the setup window shows a
  malformed `settings.json` instead of looping silently.
- Reveal a project folder in the file manager from its row and hub.
- CLI: `--vault` defaults to the configured vault; `--help` has no side effects; the
  dormant `secret` commands are hidden from help.

Out: a settings GUI, recent vaults.

## Acceptance criteria

- [x] A palette command that has a key shows it.
- [x] A resized window reopens at its size.
- [x] `"theme": "Light"` shows a warning toast.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started on `task/M29-006-shell-remaining`.
- 2026-12-14: Palette rows whose command has an action (`command_action`) draw the live
  binding as a `Kbd` at the trailing edge, read from the window keymap so user rebinding
  shows. `CommandItem::action` was not used: confirm would dispatch the action and run
  the command twice. Such rows lose the kit's query highlight (`highlight_matches` is
  crate-private in gpui-kit 0.13); marked as a shortcut.
- 2026-12-14: The shell writes `<state>/window` (`windowed|maximized x y w h`) on every
  bounds change; startup restores it only when it is at least the minimum size and
  starts on, and fits inside, a connected display. Full screen saves its windowed
  bounds. `f11`, View › Full screen and a `Toggle full screen` palette command call
  `window.toggle_fullscreen()`.
- 2026-12-14: `Config::load_for` now puts wrong value types, a bad `vault` path and
  unknown settings keys in `warnings` (they were log-only); `vault_config` in the shell
  adds unknown keymap actions, so both reach the opening toast. A failed theme save shows
  a danger toast. The setup window loads the config and shows the first warning (with a
  count) under its actions, so a malformed `settings.json` no longer sends the user back
  to setup on every launch without a word.
- 2026-12-14: Project list row menu and hub header gain Reveal in file manager (reuses
  `reveal_entry`).
- 2026-12-14: CLI parses before `app_runtime::init`, so `--help`/`--version` create no
  directories or logs; `--vault` falls back to the configured vault, then the current
  directory; `secret` is hidden from help (still callable).
- 2026-12-14: blocker outside scope, fixed: `check.sh` hung in
  `task_parsing_is_deterministic`. `task::word_start` (M29-003) trimmed only spaces and
  tabs but split on any Unicode whitespace, so a task line ending in a no-break space
  returned its own end and `parse_content` looped forever, which would also freeze the
  app on such a note. One-line fix plus `a_title_ending_in_unicode_whitespace_parses`.
- 2026-12-14: tests: `a_wrong_value_warns_and_keeps_the_default`, updated unknown/dormant
  settings tests, `palette_commands_show_their_key`,
  `settings_and_keymap_mistakes_show_a_warning_toast`, `a_resized_window_saves_its_size`,
  `a_saved_window_round_trips_and_restores_only_where_it_fits`,
  `a_malformed_settings_file_is_shown_instead_of_asking_silently`,
  `help_hides_the_dormant_secret_commands`, `the_configured_vault_is_the_default`,
  `help_and_version_have_no_side_effects`; the old log-file test now runs `note ls`.
- 2026-12-14: `CARGO_BUILD_JOBS=4 nix develop -c ./scripts/check.sh`: all checks passed,
  766 tests. UI walk under Xephyr skipped at the coordinator's request; not exercised in
  a real window (restore on a real display, F11 under the compositor, the file manager).
  `/graphify . --update` for the README/PRODUCT edits not run.

## Result

Done. Shortcuts show in the palette, the window comes back at its size, full screen is
one key, settings and keymap mistakes reach the toast and the setup window, a project
folder can be revealed, and the CLI defaults to the configured vault with a quiet
`--help`. Follow-ups: keystroke parse errors in `keymap.json` (bad key names, chords)
are still log-only because they are found while binding, before the shell exists; the
palette hint rows lose match highlighting until gpui-kit exposes it.
