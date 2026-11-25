---
id: M1-001
title: Runtime foundation
phase: M1
status: done
depends_on: [M0-004]
branch: task/M1-001-runtime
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

- [x] `app-runtime` is a workspace member with no `gpui` dependency.
- [x] `sic --version` initializes logging and still prints the version.
- [x] A run creates the log file and writes a startup line at INFO.
- [x] Unit/integration tests cover path resolution (including env overrides),
      directory creation and file logging; no test writes outside a temp directory.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo run -p app-cli -- --version
nix develop -c cargo test -p app-runtime
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: started; branch created from main after M0.
- 2026-11-25 agent: dependency choice: `tracing-subscriber` (env-filter/fmt),
  `tracing-appender` (rolling file), `dirs` for OS paths, `tempfile` for tests.
  `tracing-appender` uses `time` only to name log files; it never touches app time
  types. Recorded in D-0005.
- 2026-11-25 agent: implemented `AppPaths` (`SIC_CONFIG_DIR`/`SIC_DATA_DIR`/
  `SIC_STATE_DIR` overrides, then dirs), directory creation, and a stderr+file
  subscriber. CLI logs at `warn` on stderr and `info` in the file, so `--version`
  stays scriptable. CLI tests redirect every path to a temp directory.
- 2026-11-25 agent: tests pass: paths, directory creation, log-file marker and startup
  line, version/help/unknown-arg, log file created under the state dir. Full check
  green.

## Result

`app-runtime` owns startup: resolves config/data/state paths, creates
`state/logs`, and installs tracing with per-layer filters. `sic` initializes it before
argument parsing; `--version` and `--help` remain clean on stdout/stderr. New direct
dependencies and the `SIC_*_DIR` override contract are recorded in D-0005. Follow-ups:
JSONC settings and the tokio handle arrive with the tasks that need them; the CLI will
add vault commands in M1-006.


## Result
