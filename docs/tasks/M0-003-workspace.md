---
id: M0-003
title: Workspace skeleton
phase: M0
status: done
depends_on: [M0-001]
branch: main
---

## Goal

A minimal Cargo workspace with the domain/binary split, workspace lints, and a `sic`
binary that prints its version. No speculative crates: add members only when a task
needs them.

## Context

- Stack §2 (Rust 2024, errors), §13 (workspace layout and the GPUI isolation rule).
- `app-runtime` and the rest arrive with the tasks that need them (M1+).

## Scope

In:

- Root workspace `Cargo.toml`, resolver 3, edition 2024, `publish = false`.
- `app-core` library (no UI dependencies) with a trivial test.
- `app-cli` binary named `sic` supporting `--version` and `--help`.
- Workspace lints: forbid `unsafe`, warn on `unwrap_used`, `dbg_macro`, `todo`.
- `.gitignore` covers `target/` and local databases.

Out:

- `app-ui` (M0-002 adds it), `app-runtime`, other domain crates.
- Real CLI commands, logging, config.

## Acceptance criteria

- [x] `cargo metadata` lists `app-core` and `app-cli`.
- [x] `cargo run -p app-cli -- --version` prints `sic 0.0.0`.
- [x] `cargo run -p app-cli -- --help` prints usage; unknown args exit non-zero.
- [x] `cargo test --workspace` passes and `cargo clippy --workspace --all-targets -- -D
      warnings` is clean.
- [x] `app-core` has no `gpui` dependency.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo metadata --no-deps --format-version 1
nix develop -c cargo run -p app-cli -- --version
nix develop -c cargo run -p app-cli -- --help
nix develop -c cargo clippy --workspace --all-targets -- -D warnings
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: started during the bootstrap session.
- 2026-11-25 agent: workspace has `app-core` (lib, test) and `app-cli` (binary `sic`).
  `cargo metadata` lists both; `sic --version` prints `sic 0.0.0`; `--help` exits 0;
  an unknown argument exits 2. Three nextest tests pass; clippy is clean.
- 2026-11-25 agent: `cargo machete` reports no unused dependencies. Full check green.

## Result

Minimal workspace with the domain/binary split and workspace lints (`unsafe_code =
forbid`, clippy `unwrap_used`/`dbg_macro`/`todo` warnings). `app-ui` and `app-runtime`
are deliberately deferred to M0-002/M1. Follow-up: none.
