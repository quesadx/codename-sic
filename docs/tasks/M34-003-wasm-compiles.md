---
id: M34-003
title: app-ui compiles for wasm32 on stable Rust
phase: M34
status: doing
depends_on: [M34-002]
branch: "task/M34-003-wasm-compiles"
---

## Goal

`cargo check -p app-ui --target wasm32-unknown-unknown` passes on Rust 1.100, and
`scripts/check.sh` runs it.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md).

## Scope

In:

- `gpui-kit` without default features on wasm (no `web-threads`, no `x11`).
- cfg-gate git2, notify, notify-rust, tracing-appender, the keyring, dirs and the native
  pickers. On web the UI that depends on them is not shown.
- SQLite on wasm in memory, through libsqlite3-sys' wasm support. If that will not build,
  turn the index off on web and record why.

Out:

- Running in a browser (M34-004).

## Acceptance criteria

- [ ] The wasm check is green on stable.
- [ ] Desktop tests are unchanged.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo check -p app-ui --target wasm32-unknown-unknown
```

## Log

## Result
