---
id: M2-008
title: Minimal JSONC settings and keymap
phase: M2
status: doing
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

- [ ] A hand-written `settings.json` picks the vault and theme on launch; no CLI argument
      still opens that vault.
- [ ] A `keymap.json` override changes the effective key for at least one M2 action.
- [ ] Missing, malformed or unknown entries leave the app running with defaults and one
      actionable warning.
- [ ] Config files are never modified or created implicitly.
- [ ] `./scripts/check.sh` passes.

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

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
