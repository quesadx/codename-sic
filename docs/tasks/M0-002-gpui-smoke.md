---
id: M0-002
title: GPUI smoke window
phase: M0
status: todo
depends_on: [M0-001, M0-003]
branch: ""
---

## Goal

Prove the pinned GPUI route on this machine: the smallest `app-ui` binary using
`gpui-kit =0.11.0` opens a window on Wayland, renders text, and responds to a key. Record
the real API, build cost and native-library requirements so later UI tasks do not guess.

## Context

- Stack §3 (UI layer, GPUI distribution, fallbacks), §12 (UI tests), §14 risks 1, 2, 11,
  14, 26.
- `gpui-kit` 0.11.0 and `gpui-pre` 0.3.14 exist on crates.io (checked 2026-11-25).
- The official `gpui` crates.io route is stale; this task validates the snapshot route.

## Scope

In:

- `app-ui` crate with one minimal window: title "sic", static text, and keyboard input
  that updates visible state (proves input works).
- Exact pin `gpui-kit = "=0.11.0"`; enable Linux Wayland/X11 features the pin requires.
- `docs/spikes/gpui-smoke.md`: what compiled, how it was launched, what was observed,
  build time, native deps, known warnings.
- Accepted ADR for the GPUI route and pins.

Out:

- Real app shell, editor, assets, settings.
- Fixing upstream GPUI bugs; document them instead.
- Windows/macOS verification.

## Acceptance criteria

- [ ] `nix develop -c cargo run -p app-ui` opens a window on this Wayland session.
- [ ] Typing a key changes the visible text (input path works).
- [ ] Launching from a cold build is measured and recorded.
- [ ] Findings and any deviations from the spec are in `docs/spikes/gpui-smoke.md`.
- [ ] An accepted ADR records the route, pins, and fallback trigger.
- [ ] `./scripts/check.sh` passes.
- [ ] No `gpui` dependency outside `app-ui`.

## Verification

```
nix develop -c cargo run -p app-ui
# in another process, from the dev shell:
grim /tmp/opencode/sic-gpui-smoke.png
```

Ask the user to confirm the window if it cannot be observed from the agent session.
Record the screenshot path (do not commit large images) and the exit behaviour on close.

## Log

- 2026-11-25 agent: task created during bootstrap.

## Result
