---
id: M8-011
title: Vault folder picker
phase: M8
status: done
depends_on: []
branch: task/M8-011-vault-picker
---

## Goal

Make choosing the vault a first-run action instead of a hand-edited setting: a folder
button in the empty state and a Settings menu row open the platform folder picker, open
the chosen vault in place, and remember it in `settings.json`.

## Scope

In: `app-ui/src/shell/**`, `app-ui/src/lib.rs`, `app-runtime/src/config.rs`,
`app-runtime/src/lib.rs`, `docs/PLAN.md`, this task file. Out: a full settings screen,
theme/keymap editors, creating a vault skeleton, recent-vault lists, a custom-drawn file
browser.

## Decisions

- **Native picker, no new dependency.** GPUI's `prompt_for_paths` already reaches the
  XDG desktop portal through the pinned `ashpd` path. A Rust-drawn picker would add a
  dependency, lose the platform's bookmarks/places and be slower to build than to use.
- **Menu row, not a settings screen.** The existing Settings menu is the toolbar entry
  point; a full settings UI is unrequested surface. The empty state is the first-run
  entry point.
- **Open in place, then persist.** The shell rebuilds its vault view, index path and
  reminders from the chosen root; the tab strip and vault-scoped panes reset. Clean
  tabs are closed rather than pointing into the new vault.
- **Settings stays user-owned.** Only the `vault` key changes; other fields survive. A
  malformed file is never overwritten. JSONC comments are not preserved on save
  (shortcut in `config.rs`).

## Acceptance

- [x] The no-vault empty state offers "Choose vault folder…" and opens the picker.
- [x] Settings > "Choose/Change vault folder…" opens the same picker.
- [x] A chosen folder opens immediately: tree, notes, calendar, search index and
      reminders use the new root without a restart.
- [x] The canonical path is written to `settings.json`; other fields and unknown keys
      survive, and a malformed file is left untouched with an error.
- [x] A dirty tab or an open event draft refuses the switch with the existing message.
- [x] A cancelled picker changes nothing.
- [x] Tests cover the switch, the save and the malformed-file refusal.
- [x] `nix develop -c ./scripts/check.sh` is green.

## Verification

`nix develop -c ./scripts/check.sh`: green (clippy, 168 app-ui/app-runtime tests,
workspace tests, doctests, machete, deny, audit). Manual X11 run over the Wayland
desktop (`env -u WAYLAND_DISPLAY`, temp `SIC_*_DIR`): the empty state painted
"Choose vault folder…" and clicking it issued the portal folder request; the Settings
menu painted "Change vault folder…" above the two config links. The portal dialog itself
lives on the Wayland session and cannot be captured with the X11 recipe; the switch and
save path is covered by `choosing_a_vault_opens_it_and_remembers_it`.

## Log

- 2026-12-09: started; native `prompt_for_paths` choice confirmed against the pinned
  GPUI source.
- 2026-12-09: added `AppPaths::save_vault` with a malformed-file refusal and an atomic
  write; added `Shell::choose_vault`/`open_vault_at`, the empty-state button and the
  Settings row; reminders now follow a vault switch through a shared root.
- 2026-12-09: full check green; manual X11 smoke done.

## Result

Vault setup no longer requires editing `settings.json` by hand. The empty state and the
Settings menu open the platform folder picker (XDG portal on Linux, no new dependency),
open the chosen folder in place, and persist its canonical path while keeping the other
settings fields. Dirty tabs and open event drafts refuse the switch; a malformed
settings file is never overwritten. Reminders, the search index, tree, tasks, calendar
and tabs all reset to the new vault. Follow-ups: a full settings screen and a
recent-vault list are still out of scope; JSONC comments are not preserved on save.
