---
id: M34-002
title: All file access goes through app_core::fs
phase: M34
status: doing
depends_on: [M34-001]
branch: "task/M34-002-fs-seam"
---

## Goal

Every crate reads and writes files through `app_core::fs`, which on desktop is
`pub use std::fs::*`. Nothing changes for the user. Clippy rejects `std::fs` outside the seam, so the
web build cannot break at run time unnoticed.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md).

## Scope

In:

- `app-core/src/fs.rs`: the desktop re-export.
- Swap the `std::fs` imports in every crate, tests included.
- `clippy.toml` `disallowed-methods` / `disallowed-types` for `std::fs`.

Out:

- The wasm implementation (M34-004).

## Acceptance criteria

- [ ] `grep -rn 'std::fs' app-*/src` finds only `app-core/src/fs.rs`.
- [ ] Clippy fails on a new `std::fs::write` call.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
