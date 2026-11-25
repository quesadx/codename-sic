# D-0005: Runtime dependencies for logging and paths

- Status: accepted
- Date: 2026-11-25
- Task: M1-001

## Context

`app-runtime` needs structured logging to stderr and a file, plus OS-appropriate config,
data and state directories. The stack already names `tracing`, `tracing-subscriber` and
`tracing-appender`; no directory crate was selected.

## Decision

Add `tracing-subscriber` 0.3 (env-filter, fmt), `tracing-appender` 0.2, `dirs` 6 (already
in the GPUI tree), `thiserror` 2, and `tempfile` 3 for tests. All are permissively
licensed. `tracing-appender` uses `time` only to name rotated log files; it does not
provide application time types and does not breach the jiff/chrono rule.

Paths resolve in this order: `SIC_CONFIG_DIR`/`SIC_DATA_DIR`/`SIC_STATE_DIR` overrides,
then `dirs` (XDG on Linux, Library/AppData on macOS/Windows). The app-specific directory
is `sic`; logs live under `state/logs`.

## Consequences

The CLI and UI share one startup path, and tests can redirect every write with the
`SIC_*_DIR` variables. The terminal stays quiet at warn level by default while the file
records info; `RUST_LOG` raises both. Revisit the direct `dirs` dependency if it drifts
from `gpui-component`'s tree.
