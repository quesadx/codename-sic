---
id: M34-003
title: app-ui compiles for wasm32 on stable Rust
phase: M34
status: done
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

- [x] The wasm check is green on stable.
- [x] Desktop tests are unchanged.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo check -p app-ui --target wasm32-unknown-unknown
```

## Log

- 2026-12-15 agent: `gpui-kit` on wasm with default features off (`gpui-pre`,
  `component`, `assets`, `syntect`), so no `web-threads`/`wasm_thread` and no nightly.
  rusqlite on wasm adds `ffi-sqlite-wasm-rs` (sqlite-wasm-rs 0.6.3, MIT); its C needs a
  wasm-capable clang, so the dev shell sets `CC_/AR_wasm32_unknown_unknown` to unwrapped
  clang and llvm-ar, and Linux CI installs `clang llvm` and the wasm target.
  Desktop-only pieces swap in a stub module on wasm through `#[cfg_attr(target_family =
  "wasm", path = ...)]`, and their callers are unchanged: app-git (`web.rs`: every path is not a
  repository), app-runtime watcher (`watch_web.rs`: unsupported) and logging
  (`logging_web.rs`: nothing installed), app-ui reminder pop-up (no-op). On wasm,
  `gpui_kit::assets::Assets` is a struct with an endpoint, so `AppAssets` holds one
  (`Assets::new("")`; on desktop it ignores the endpoint).
- `check.sh` runs `cargo check -p app-ui --target wasm32-unknown-unknown` when the wasm
  C compiler is set. Clippy on wasm flags `drop_non_drop` because `std::fs::File` is a
  no-Drop stub there; that goes away when M34-004's in-memory `File` replaces it.
- `./scripts/check.sh`: all checks passed, web build step included.

## Result

`app-ui` and every crate it uses compile for `wasm32-unknown-unknown` on Rust 1.100;
desktop tests are unchanged. Carried into M34-004: enable jiff's `js` feature on wasm
(the clock otherwise panics), choose the icon endpoint for a subpath deployment, switch
the wasm step to clippy once `app_core::fs::File` is ours.
