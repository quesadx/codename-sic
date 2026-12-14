---
id: M29-005
title: Settings, window and app basics
phase: M29
status: done
depends_on: []
branch: "task/M29-005-shell-settings"
---

## Goal

The app behaves like a finished desktop app: settings can always be opened, mistakes in
them are reported, the window says what is open and comes back where it was, shortcuts
are discoverable, and destructive project actions ask first.

## Context

D-0013 (settings), D-0046 (project registry), D-0048 (`.ksic/` storage), the UI
conventions in AGENTS.md (dialogs). Release audit 2026-12-14.

## Scope

In:

- Settings › Open settings.json / keymap.json create a commented starter file in the
  vault's `.ksic/` when none exists, then open it.
- An About ksic row (version) in the Settings menu.
- Window title: note or view, an unsaved mark, the vault name.
- Remove project asks first through the standard dialog.
- `ksic --help` / `--version` print and exit instead of opening a vault named `--help`.
- `note::FindInNote` is a configurable action.
- View › Tasks and Projects are disabled without a vault, as Home and Calendar are.

Moved to M29-006: palette key hints, window size and full screen, settings and keymap
mistakes reaching the warning toast, reveal a project folder, CLI `--vault` default.

Out: a settings GUI, recent vaults, per-vault keymap reload on vault switch.

## Acceptance criteria

- [x] On a fresh config, Open keymap.json creates and opens a file.
- [x] The window title names the note and the vault and marks unsaved changes.
- [x] Remove project opens a dialog; Cancel keeps the registry entry.
- [x] `ksic --version` prints the version and exits 0.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: `AppPaths::ensure_vault_file` writes a starter once (never over an
  existing file) and the Settings menu rows open it; the keymap starter lists
  `CONFIGURABLE_ACTIONS` so it cannot drift. About shows `ksic <version>` as a notice.
  `Shell::title_text` feeds `set_window_title` only on a change. The remove-project
  dialog follows the unsaved dialog's anatomy: Remove alone at the leading edge, Cancel
  ghost, Enter and Escape keep the project. `informational` handles `--help`/`--version`
  before the runtime starts.
- 2026-12-14: tests: `a_missing_settings_file_is_created_once_and_never_overwritten`,
  `the_starter_settings_and_keymap_files_load_without_warnings`,
  `the_window_title_names_the_note_the_vault_and_unsaved_text`,
  `help_and_version_print_instead_of_opening_a_vault`, and the updated
  `a_gone_folder_is_missing_until_the_user_removes_it`.

## Result

Done for the items above; the rest moved to M29-006. Not exercised in a real window.
