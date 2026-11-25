---
id: M1-001
title: Runtime foundation
phase: M1
status: todo
depends_on: [M0-004]
branch: ""
---

## Goal

An `app-runtime` crate that initializes logging and resolves app data/config/state
paths, so the CLI and later the UI share one startup path. No GPUI types.

## Context

- Stack §2 (tracing, errors), §13 (app-runtime owns settings, logging, tokio handle).
- D-0001/D-0002 for toolchain and advisory policy.

## Scope

In:

- `app-runtime` library crate; add it to the workspace and `app-cli`.
- `init_logging`: stderr plus a rolling file under the OS state directory, with a
  fallback to the current directory when the state dir is unavailable.
- Path helpers for config, data and state with XDG/Windows/macOS conventions.
- `thiserror` in the library; `anyhow` at the CLI edge.
- A decision record for any new dependency (e.g. `tracing-appender`, dirs crate).

Out:

- Settings JSONC, tokio runtime, file watching, UI.
- Log rotation policy beyond a size/date cap.

## Acceptance criteria

- [ ] `app-runtime` is a workspace member with no `gpui` dependency.
- [ ] `sic --version` initializes logging and still prints the version.
- [ ] A run creates the log file and writes a startup line at INFO.
- [ ] Unit tests cover path resolution with injected env/home values and log-level
      filtering; no test writes outside a temp directory.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo run -p app-cli -- --version
nix develop -c cargo test -p app-runtime
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.

## Result
