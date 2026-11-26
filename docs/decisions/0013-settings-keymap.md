# D-0013: Minimal JSONC settings and keymap

- Status: accepted
- Date: 2026-11-25
- Task: M2-008

## Context

M2 has real palette, save and quit actions, but their keys and the startup theme/vault
are still compiled in. Stack §2 already selects `serde_json_lenient` for hand-written
JSONC, and §13 assigns settings to `app-runtime`. D-0005 defines the config directory
and its `SIC_CONFIG_DIR` test override. M2 needs editable defaults without a settings
UI, config watcher or schema surface.

## Decision

`app-runtime::Config::load` reads `settings.json` and `keymap.json` from
`AppPaths::config_dir()` before GPUI opens a window. It never creates or rewrites
either file. Missing files are normal. A malformed file logs one warning and falls
back independently; unknown fields/actions and invalid keys log warnings and are
ignored.

`settings.json` has two optional fields:

- `vault`: an absolute path, `~`/`~/path`, or a path relative to the config directory.
  The first CLI argument wins when present.
- `theme`: `dark` (default) or `light`. The existing theme module applies the mode
  while retaining the single blue accent.

`keymap.json` maps GPUI action ids to one keystroke string or an array of strings.
The configurable actions and defaults are:

| Action id | Default |
|---|---|
| `palette::OpenNotes` | `ctrl-p` |
| `palette::OpenCommands` | `ctrl-shift-p` |
| `note::SaveNote` | `ctrl-s` |
| `tasks::ToggleTasks` | `ctrl-t` |
| `tasks::ToggleAgenda` | `ctrl-g` |
| `tasks::QuickCapture` | `ctrl-n` |
| `palette::Quit` | `ctrl-q` |

An override replaces that action's defaults; it does not merge with them. An empty
array disables the action. If every supplied key is invalid, the built-in default
remains. Keystrokes use GPUI's modifier/key syntax (for example `ctrl-shift-s` or
`f6`); `secondary-` follows the host platform. Single-character keys, standard named
keys and function keys are accepted. Chords, per-scope maps and arbitrary command
registration remain out of scope. `f5` preview and palette Escape stay fixed.

Add `serde` 1 with `derive` and `serde_json_lenient` 0.2.4 to `app-runtime`; both are
MIT/Apache-2.0 and already selected by the stack. `app-ui` uses its existing
`tracing` dependency directly to report unknown actions/keys. Do not add a direct
`schemars` dependency until there is a schema or completion surface.

## Consequences

Users can edit startup behavior with a text editor, and tests can point
`SIC_CONFIG_DIR` at a fixture without touching real configuration. Broken config
cannot block startup or cause a write to the user's files. GPUI types stay in
`app-ui`; runtime exposes only paths, strings and maps. The small named-key
allow-list deliberately rejects typos such as `ctrl-banana`, but does not yet cover
every platform-specific XKB symbol; broaden it when a user needs one. Revisit the
format when settings UI, live reload or schema-backed completion is scheduled.
