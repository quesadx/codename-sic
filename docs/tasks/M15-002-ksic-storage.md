---
id: M15-002
title: .ksic storage and the inbox setting
phase: M15
status: done
depends_on: [M15-001]
branch: task/M15-002-ksic-storage
---

## Goal

Settings and keymap live in `<vault>/.ksic/`, the capture inbox is a setting, and the
disposable/durable split is explicit. D-0048 must be accepted before this starts.

## Context

- D-0048 sets the storage rules, the read-through fallback and the `inbox` setting.
- Both hardcoded `"Inbox.md"` sites (`shell/mod.rs:109`, `shell/rows.rs:187`) read the
  setting after this task.
- Per-folder `Inbox.md` creation stops in M15-005 (capture routing); this task only
  introduces the setting.

## Scope

In: `app-runtime` settings/keymap loading, `.ksic/.gitignore`, the `inbox` setting, the
two call sites, palette **Open inbox**, tests.

Out: capture routing, `projects.json`, per-vault UI for editing settings, deleting or
moving any old config file.

## Acceptance criteria

- [x] `settings.json` and `keymap.json` are read from `.ksic/`; a vault without them falls
      back to the old config-directory file; old files are never deleted or moved.
- [x] An unreadable or unparsable file keeps defaults, shows a visible warning and is
      never overwritten.
- [x] Writes are atomic (temp file, sync, rename).
- [x] `.ksic/.gitignore` is written containing `workspace.json` and nothing else is
      added to it.
- [x] `inbox` (vault-relative, default `Inbox.md`) replaces both hardcoded sites; a task
      row hides its source note only for that file.
- [x] Palette **Open inbox** opens (and creates on first use) the configured note.
- [x] Tests: fallback, unreadable file keeps defaults, atomic write, `inbox` default and
      override.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-runtime -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: started. D-0048 is still `proposed`; the user named this task and its
  scope explicitly, as for M15-001, so it went ahead. The ADR stays `proposed`.
- 2026-12-12 agent: `app-runtime`. `Config::load_for(paths, vault)` reads the vault's
  `.ksic/settings.json` and `.ksic/keymap.json` when they exist, else the config-directory
  files (never moved, deleted or rewritten by a read). A vault file that exists but is
  unreadable, malformed or not an object keeps the defaults and does not fall through to
  the old file behind it. `vault` is still read only from the config-directory file: it
  is needed before any vault is open. `Config.warnings` carries one line per unreadable
  file. `AppPaths::vault_file(vault, name)` names the file in effect; `save_theme` writes
  that file and refuses to replace one that does not parse, and never creates a vault
  `settings.json`. `Workspace::save` now writes `.ksic/.gitignore` (`workspace.json`) once
  and leaves an existing one alone. Writes were already atomic (`write_atomic`); it now
  has direct tests.
- 2026-12-12 agent: `inbox` (default `Inbox.md`) must be a vault-relative `.md` path with
  no `..`, no dot-prefixed segment and not under the root `calendar/`; anything else warns
  and keeps the default. `Shell.inbox` replaces the `CAPTURE_NOTE` const at both named
  sites (`shell/tasks.rs` capture target and `task_source` in `shell/rows.rs`), plus the
  palette prompt text. The per-folder `Inbox.md` name stays as `PROJECT_INBOX` until
  M15-005 stops creating it. A task row now hides its source only when its path is the
  inbox, so a per-folder `Inbox.md` row reads `... - Inbox` (one existing test updated).
  Palette **Open inbox** creates the note on first use and opens it.
- 2026-12-12 agent: warnings show as one danger toast when the shell loads (and on a vault
  switch, ahead of "Opened vault"). The Settings menu's "Open settings.json" and
  "Open keymap.json" now open the file in effect.
- 2026-12-12 agent: tests: `app-runtime` (`a_vault_without_ksic_files_falls_back_to_the_config_directory`,
  `vault_files_win_over_the_config_directory`, `the_configured_vault_supplies_its_own_ksic_files`,
  `an_unreadable_vault_file_keeps_defaults_warns_and_is_never_overwritten`,
  `save_theme_writes_the_file_in_effect`, `inbox_defaults_and_overrides_but_only_to_a_visible_vault_note`,
  `write_atomic_replaces_whole_files_and_leaves_no_temp_file`,
  `a_failed_atomic_write_keeps_the_target_and_cleans_up`,
  `saving_writes_a_gitignore_for_only_the_disposable_file`) and `app-ui`
  (`the_inbox_setting_is_the_capture_note`, `without_a_setting_the_inbox_is_inbox_md`,
  `a_task_row_hides_its_source_only_for_the_inbox`, `open_inbox_creates_and_opens_the_configured_note`,
  `open_inbox_is_a_palette_command`, `an_unreadable_vault_file_warns_and_is_left_alone`).
  The palette command-list test gained the new row.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passes ("all checks passed").
- 2026-12-12 agent: Xephyr evidence on a vault whose `.ksic/settings.json` was cut off
  mid-object (screens under `/tmp/claude-1000/-home-quesadx-github-codename-sic/aba981cb-afcf-4395-81ec-42e71528807c/scratchpad/ev/`
  are session scratch, not kept): `warning.png` shows the red toast naming the file and the parse error;
  running **Open inbox** from the palette created and opened `Inbox.md` (the default,
  because the configured one was unreadable); the broken file was byte-identical
  afterwards, and `.ksic/.gitignore` held exactly `workspace.json`.

## Result

Settings and keymap load from `<vault>/.ksic/` with a read-through fallback to the old
config-directory files; unreadable files keep defaults, warn in a toast and are never
overwritten. `.ksic/.gitignore` ignores only `workspace.json`. The `inbox` setting replaces
the hardcoded `Inbox.md` at both sites, and the palette gains **Open inbox**. Not done, by
scope: a vault's keymap and theme apply from the next launch after an in-app vault switch
(only the inbox follows the switch); a bad individual field such as `theme` is still
log-only, not a toast; `inbox` in a folder that does not exist fails with the usual create
error. Follow-up: none new; M15-003 is next and D-0048 still needs acceptance.
