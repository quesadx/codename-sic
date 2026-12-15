---
id: M34-004
title: The workspace runs in a browser on an in-memory vault
phase: M34
status: doing
depends_on: [M34-003]
branch: "task/M34-004-web-entry"
---

## Goal

A new `app-web` crate builds a static bundle that opens the ksic workspace in a browser
canvas, on the wasm side of `app_core::fs` (an in-memory tree) with a sample vault.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md). Upstream reference: the gpui-kit
`story-web` entry point, fonts and loader.

## Scope

In:

- `app-web` cdylib: `run()`, bundled fonts, icon endpoint, loader HTML.
- The wasm `app_core::fs` in-memory tree, with tests.
- `wasm-bindgen-cli` in the dev shell; `scripts/build-web.sh`.

Out:

- WebDAV (M34-005).

## Acceptance criteria

- [ ] The bundle loads in Chromium and Firefox, and typing in the editor, the palette and the panes all work.
- [ ] First-load size recorded in `docs/PERFORMANCE.md`.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/build-web.sh
nix develop -c python3 -m http.server -d target/web
```

## Log

## Result
