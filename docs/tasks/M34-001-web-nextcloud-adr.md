---
id: M34-001
title: Decide the web build and Nextcloud plan
phase: M34
status: done
depends_on: []
branch: "task/M34-001-web-nextcloud-adr"
---

## Goal

D-0058 records how ksic runs in the browser and how Nextcloud returns, and phase M34 has
task files.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md), [D-0034](../decisions/0034-remote-sync-dormant.md).

## Scope

In:

- D-0058, the M34 task files, PLAN and the decisions index, the D-0034 status note.

Out:

- Code.

## Acceptance criteria

- [x] D-0058 accepted and indexed; D-0034 marked as narrowed by it.
- [x] M34 tasks listed in PLAN "Next".
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: trial `cargo check -p app-ui --target wasm32-unknown-unknown`. It
  fails only in rusqlite, libgit2-sys, notify-debouncer-full, notify-rust,
  tracing-appender and wasm_thread (nightly `#![feature]`, pulled by `gpui-kit`'s default
  `web-threads`). The crates make about 460 `std::fs` calls over about 20 functions. User
  answers: start now, full app on web, wake desktop Nextcloud sync, web secrets in memory
  only, pick the cleanest scalable CORS option (same-origin client; `ksic serve` proxy or
  same-domain hosting).

## Result

D-0058 accepted; D-0034 narrowed to Google Drive and CalDAV; AGENTS.md now requires
`app_core::fs` and says Nextcloud is live again. Phase M34 has tasks 002–007 in PLAN
"Next" (renumbered from M33, which a parallel session uses for math blocks). Evidence:
`./scripts/status.sh` lists M34-001…007 with no duplicate IDs; `./scripts/check.sh`
green. Next: M34-002.
