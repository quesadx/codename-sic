---
id: M2-008
title: Minimal JSONC settings and keymap
phase: M2
status: done
depends_on: [M2-003, M2-005]
branch: task/M2-008-settings-keymap
---

## Goal

Make the defaults editable without recompiling: a small JSONC settings file and a keymap
file under `app-runtime`'s config directory, loaded before the window opens. Missing or
broken files fall back to the built-in defaults and never block startup.

## Context

- Stack §2 (`serde_json_lenient` for JSONC, `schemars` for schemas), §13 (`app-runtime`
  owns settings), D-0005 (paths).
- Defaults live in code: vault from the CLI argument, dark theme, M2-003 keybindings.
- Fonts, pane sizes and schema-backed completion are later; keep this file small.

## Scope

In:

- `settings.json` (JSONC): `vault` (absolute or `~`-prefixed; relative resolves against
  the config directory), `theme` (`dark` | `light`). CLI `VAULT` wins over the file.
- `keymap.json` (JSONC): action id -> keystroke string or string array, overriding the
  built-in bindings for the M2 actions (note switcher, command palette, save, quit).
- Load both before opening the window; missing files are fine, malformed files log one
  warning and fall back, unknown actions/keys are logged and skipped. Never rewrite either
  file.
- Wire the settings theme mode through the M2-001 theme module; keep the single accent.
- Tests: comments/trailing commas parse, malformed settings/keymap fall back, CLI vault
  overrides the file, `~` and relative vault paths resolve, keymap override dispatches,
  unknown entries are ignored.
- ADR for the settings/keymap format and the new dependencies (`serde`,
  `serde_json_lenient`). `schemars` is deferred until a schema/completion surface exists.

Out:

- Settings UI, file watcher for config edits, per-scope keymaps, chord bindings,
  command registry, theme files or font settings.
- Auto-writing the last vault into settings.

## Acceptance criteria

- [x] A hand-written `settings.json` picks the vault and theme on launch; no CLI argument
      still opens that vault.
- [x] A `keymap.json` override changes the effective key for at least one M2 action.
- [x] Missing, malformed or unknown entries leave the app running with defaults and one
      actionable warning.
- [x] Config files are never modified or created implicitly.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/sic-config nix develop -c cargo run -p app-ui
nix develop -c ./scripts/check.sh
```

Record the settings/keymap fixtures, the resolved vault/theme and the overridden key in
the log.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.
- 2026-11-25 agent: branch `task/M2-008-settings-keymap`; started.
- 2026-11-25 agent: added read-only `app-runtime::Config` loading for JSONC
  `settings.json`/`keymap.json` with `serde` + `serde_json_lenient 0.2.4`. Settings
  resolve absolute, `~` and config-relative vault paths; the first CLI argument wins.
  Malformed files warn once and fall back independently. Unknown settings fields,
  actions and keys warn and are ignored. No config file is created or rewritten.
  D-0013 records the format, dependencies and deferred `schemars` work.
- 2026-11-25 agent: the four configurable actions are `palette::OpenNotes`
  (`ctrl-p`), `palette::OpenCommands` (`ctrl-shift-p`), `note::SaveNote` (`ctrl-s`) and
  `palette::Quit` (`ctrl-q`). Overrides replace defaults; arrays allow alternatives,
  an empty array disables an action, and all-invalid entries restore the default.
  GPUI validates dynamic keystrokes in `app-ui`; standard named/function keys and
  single characters are accepted, chords remain out of scope. Theme mode now flows
  through `theme::init` without changing the single accent. Removed the hard-coded
  `ctrl-s` save hint so custom bindings do not show misleading UI copy.
- 2026-11-25 agent: `nix develop -c cargo test -p app-ui --locked` passes 27/27,
  including custom switcher array/function-key dispatch, custom save dispatch,
  unknown-entry fallback, empty-array unbinding, dark/light accent checks and CLI
  precedence. `nix develop -c cargo test -p app-runtime --locked` passes 14 tests
  with one existing manual watcher test ignored, including JSONC comments/trailing
  commas, independent malformed fallback, missing-file non-creation and path
  resolution.
- 2026-11-25 agent: desktop fixture
  `/tmp/opencode/sic-m2-008-config/settings.json` contains
  `"vault": "../sic-m2-008-vault", "theme": "light"`; it resolved to
  `/tmp/opencode/sic-m2-008-vault`. Its `keymap.json` maps OpenNotes to
  `["ctrl-o", "f6"]`, OpenCommands to `ctrl-shift-o`, SaveNote to `ctrl-shift-s`
  and Quit to `ctrl-shift-q`. A 10-second Wayland run stayed alive with no config
  warnings. X11 screenshots confirmed the relative vault and light theme;
  `ctrl-p` did nothing while `ctrl-o` opened the note palette. After typing
  ` EDITED`, `ctrl-s` left `alpha.md` unchanged and dirty; `ctrl-shift-s` wrote the
  exact fourth line ` EDITED` and cleared dirty state. `ctrl-shift-o` opened the
  command palette and `ctrl-shift-q` exited. Settings/keymap SHA-256 hashes were
  unchanged before/after. Screenshots: `/tmp/opencode/sic-m2-008-initial.png`,
  `-old-key.png`, `-custom-key.png`, `-dirty.png`, `-old-save.png`, `-saved.png`,
  `-commands.png`.
- 2026-11-25 agent: a second X11 launch passed
  `/tmp/opencode/sic-m2-008-cli-vault` alongside the same settings file. The status
  bar showed `sic-m2-008-cli-vault · 1 note` and only `cli.md`, proving CLI precedence
  (`/tmp/opencode/sic-m2-008-cli-override.png`). Separate malformed and unknown
  fixture runs each stayed alive for eight seconds: each malformed file emitted one
  actionable warning, and `futureOption`, `future::Action` and `ctrl-banana` were
  reported and ignored (`/tmp/opencode/sic-m2-008-malformed.log`,
  `/tmp/opencode/sic-m2-008-unknown.log`).
- 2026-11-25 agent: `SIC_CONFIG_DIR=/tmp/opencode/sic-m2-008-config ... nix develop
  -c cargo run -p app-ui --locked` stayed alive for the 10-second verification window.
  `nix develop -c ./scripts/check.sh` passes fmt, clippy, nextest, doctests, machete,
  deny, audit, task board and dependency policy. Audit reports the existing nine
  allowed unmaintained-crate warnings and no vulnerabilities.

## Result

M2 ships editable startup defaults: read-only JSONC settings choose vault/theme and
JSONC keymaps replace the four M2 action bindings before the window opens. Missing or
broken config cannot block startup, and user config files are never written. Theme,
CLI precedence, real key dispatch, atomic custom-key save and fallback behavior are
covered by tests and Linux desktop evidence. D-0013 documents the accepted format and
the deliberate standard-named-key limit. Follow-ups: none new. M3 task files are not
cut yet; the next planning step is the M3 task parser/index work described in
`docs/PLAN.md`.
