# sic

A local-first, keyboard-driven desktop workspace for Markdown notes, calendar, tasks
and projects. Built in Rust on GPUI, aimed at developers.

**Status:** M3 tasks in progress: parser, task view, toggle and quick capture.

## Development

The dev shell is pinned with Nix (nixos-unstable input, 26.11 pre-release) and provides Rust 1.99.1,
cargo-nextest, cargo-deny, and the native libraries GPUI needs:

```sh
nix develop
./scripts/check.sh
cargo run -p app-cli -- --version
cargo run -p app-ui        # GPUI smoke window
```

Without an interactive shell:

```sh
nix develop -c ./scripts/check.sh
```

## Configuration

The desktop app reads optional `settings.json` and `keymap.json` from the `sic`
config directory (`$XDG_CONFIG_HOME/sic` on Linux, or `$SIC_CONFIG_DIR` when set).
The files support JSONC comments and trailing commas. Missing or broken files fall
back to defaults; the app never creates or rewrites them.

```jsonc
// settings.json
{
  "vault": "~/notes",
  "theme": "light",
}
```

```jsonc
// keymap.json
{
  "palette::OpenNotes": ["ctrl-p", "ctrl-o"],
  "palette::OpenCommands": "ctrl-shift-p",
  "note::SaveNote": "ctrl-s",
  "tasks::ToggleAgenda": "ctrl-g",
  "tasks::QuickCapture": "ctrl-n",
  "calendar::ToggleCalendar": "ctrl-shift-c",
  "palette::Quit": "ctrl-q",
}
```

A relative vault path resolves against the config directory. A vault passed as the
first command-line argument overrides `settings.json`. Keymap entries replace the
defaults for that action; an empty array disables it. See
[D-0013](docs/decisions/0013-settings-keymap.md) for the accepted syntax and limits.

The desktop calendar reads the vault's `calendar/` folder as a vdir collection (one
`.ics` file per event) and opens with `ctrl-shift-c`; see
[D-0021](docs/decisions/0021-calendar-views.md).

## Docs

- [AGENTS.md](AGENTS.md) — rules and workflow for agents and contributors.
- [docs/PLAN.md](docs/PLAN.md) — phases, exit gates, task board.
- [docs/PRODUCT.md](docs/PRODUCT.md) — product scope and UX principles.
- [stack_revision_2.md](stack_revision_2.md) — the technical stack.
- `./scripts/status.sh` — current task board.

## Licence

TBD.
