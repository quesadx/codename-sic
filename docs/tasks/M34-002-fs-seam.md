---
id: M34-002
title: All file access goes through app_core::fs
phase: M34
status: done
depends_on: [M34-001]
branch: "task/M34-002-fs-seam"
---

## Goal

Every crate reads and writes files through `app_core::fs`, which on desktop is
`pub use std::fs::*`. Nothing changes for the user. `scripts/check.sh` rejects `std::fs` outside the seam, so the
web build cannot break at run time unnoticed.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md).

## Scope

In:

- `app-core/src/fs.rs`: the desktop re-export.
- Swap the `std::fs` imports in every crate, tests included.
- A `scripts/check.sh` grep that fails on `std::fs` in the crates that run on web.

Out:

- The wasm implementation (M34-004).

## Acceptance criteria

- [x] In app-core, app-runtime, app-projects, app-calendar and app-ui, `std::fs` appears only in `app-core/src/fs.rs`.
- [x] `scripts/check.sh` fails on a new `std::fs::write` call.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: added `app-core/src/fs.rs` (`pub use std::fs::*`) and swapped
  `std::fs` for `app_core::fs` (`crate::fs` inside app-core) in app-core, app-runtime,
  app-projects, app-calendar and app-ui, tests included; `app-calendar` now depends on
  `app-core`. A clippy rule cannot tell the re-export from `std::fs`, so a grep step in
  `scripts/check.sh` enforces the seam; it matched a planted `std::fs::write` in
  app-projects and is clean otherwise. First check run failed on rustfmt only; fixed
  with `cargo fmt`; second run: all checks passed.

## Result

All file access in the crates that will run on web goes through `app_core::fs`; desktop
behaviour is unchanged (full test suite green). `scripts/check.sh` fails on `std::fs` in
those crates. app-git, app-cli and app-sync stay on `std::fs` (desktop-only). Next:
M34-003.
