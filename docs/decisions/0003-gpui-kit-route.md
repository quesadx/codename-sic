# D-0003: Adopt the gpui-kit 0.11.0 snapshot route

- Status: accepted
- Date: 2026-11-25
- Task: M0-002

## Context

The stack requires GPUI but official `gpui` on crates.io is stale and Zed's internal
`gpui_*` crates are not publishable. `gpui-kit` is the actively maintained umbrella
route: it pins a matching `gpui-pre` snapshot plus `gpui-base`, `gpui-component` and
assets so the application depends on one crate.

## Decision

Depend on `gpui-kit = "=0.11.0"` only in `app-ui`. It provides `application()`, `init()`,
`open_window()` and the GPUI facade. Pin exactly; upgrade in dedicated tasks after
reading the release notes and re-running the UI smoke test.

## Consequences

GPUI churn is contained in `app-ui` and one dependency line. The risk is a single
maintainer and frequent breaking releases; exact pins make upgrades deliberate. If the
route fails, the stack §3 fallbacks apply. S1 (`docs/archive/spikes/gpui-smoke.md`) passes on
Linux/Wayland as of 2026-11-25, so this is accepted.
