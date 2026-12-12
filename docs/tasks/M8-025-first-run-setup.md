---
id: M8-025
title: First-run vault setup
phase: M8
status: done
depends_on: []
branch: task/M8-025-first-run-setup
---

## Goal

Give the first run both ways in: create a vault folder (name, location, Change…) or
open an existing folder. The one "Choose vault folder…" action from M8-012 only opened.

## Context

- A new user has no vault folder to open; they had to make one in a file manager first.
- `dirs::home_dir()` is a proposed parent, not a requirement: Change… picks another and
  the native picker stays platform-owned.
- Creating a folder is user data, so a failed or refused create must say why on the
  surface and never overwrite: `create_dir` fails on an existing name and the message
  points at Open folder… instead.

## Scope

In: `app-ui/src/shell/onboarding.rs` (new), `app-ui/src/shell/mod.rs`,
`app-ui/src/shell/content.rs`, `app-ui/src/shell/tests.rs`,
`app-runtime/src/paths.rs`, `app-runtime/src/lib.rs`, `docs/DESIGN.md`,
`docs/PRODUCT.md`, this task file.

Out: template vault content, recent-vault lists, settings/theme changes, the no-vault
error state, the calendar day-list leading column.

## Acceptance criteria

- [x] With no vault open the surface shows the title, one sentence on what a vault is,
      a Create a vault form and an Open an existing folder action.
- [x] The name field holds focus on first paint; Enter creates the vault.
- [x] A blank name, a path separator, an existing folder and a create error each leave
      an inline message and create nothing.
- [x] Create opens the new folder as the vault; Open uses the native picker.
- [x] Change… picks the parent; the surface shows the chosen location.
- [x] All three actions share one trailing edge; the primary is the only filled control.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
      pass.
- [x] Xephyr evidence at 1200×800 and 640×480 recorded.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M8-025-first-run-setup`. `impeccable layout` pass over
  the new surface under Xephyr at 1200×800, 640×480 and 200% zoom; it found the three
  action alignments and confirmed the seams, 8/16px rhythm and 32rem column.
- 2026-12-11 agent: moved Create vault, Open folder… and Open config folder onto one
  trailing edge.
- 2026-12-11 agent: implemented `shell/onboarding.rs`: the name field is focused on
  first paint and Enter creates, the parent defaults to `home_dir()` and Change… uses
  the one native picker, and blank, separator, existing-folder and create errors stay
  inline as one alert line. Creating a folder reuses `open_vault_at`, so tabs, index,
  reminders and the saved settings path follow the new vault.
- 2026-12-11 agent: `cargo test -p app-ui` 286 passed; `nix develop -c
  ./scripts/check.sh` green; Xephyr shots at 1200×800 and 640×480 show the create form
  enabled/disabled and the trailing actions.

## Result

A first run now offers both ways in on one centred surface. **Create a vault** takes a
name and a location (home by default, Change… for another folder) and opens the new
folder immediately; **Open an existing folder** keeps the native picker for vaults that
already exist, including Obsidian folders. The name field holds focus, Enter commits,
and every refusal (blank name, path separator, existing folder, filesystem error) is a
one-line inline message that creates nothing. The rail and sidebar still wait for a
vault, and a vault-open error still keeps the sidebar message. Accepted limits: no
recent-vault list and no template content; a name that already exists is refused
rather than opened. At 200% zoom in a 640×480 window the sheet is taller than the body,
so the focused name field starts below the fold until the user scrolls; shortcut: no
scroll-to-focus on first run, upgrade when a zoomed first run is reported.
