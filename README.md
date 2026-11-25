# sic

A local-first, keyboard-driven desktop workspace for Markdown notes, calendar, tasks
and projects. Built in Rust on GPUI, aimed at developers.

**Status:** M0 complete; M1 (headless vault) in progress — runtime foundation done.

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

## Docs

- [AGENTS.md](AGENTS.md) — rules and workflow for agents and contributors.
- [docs/PLAN.md](docs/PLAN.md) — phases, exit gates, task board.
- [docs/PRODUCT.md](docs/PRODUCT.md) — product scope and UX principles.
- [stack_revision_2.md](stack_revision_2.md) — the technical stack.
- `./scripts/status.sh` — current task board.

## Licence

TBD.
