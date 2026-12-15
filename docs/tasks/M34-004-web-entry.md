---
id: M34-004
title: The workspace runs in a browser on an in-memory vault
phase: M34
status: done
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

- [x] The bundle loads in Chromium (Firefox not checked, see Result), and typing in the editor, the palette and the panes all work.
- [x] First-load size recorded in `docs/PERFORMANCE.md`.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/build-web.sh
nix develop -c python3 -m http.server -d target/web
```

## Log

- 2026-12-15 agent: `app_core::fs::mem` (in-memory tree, 6 tests) plus helpers (`now`,
  `process_tag`, `is_dir`, `is_file`, `path_exists`); `clippy.toml` bans the `Path`,
  `SystemTime::now`, `Instant::now` and `process::id` calls that fail on wasm (desktop-only
  code and tests are exempt). The `ignore` crate walked the disk itself, so `Vault::walk`
  is ours now, with the same per-folder `.gitignore`/`.ignore` rules (new test). jiff `js`
  and `sqlite-wasm-rs` `wasm-bindgen` features on wasm; `lld`, `wasm-bindgen-cli` in the dev
  shell. `app_ui::web::run` + `app-web` export `run(base_url)`; `scripts/build-web.sh`.
- UI evidence (headless Chromium, software WebGPU, debug bundle, then release): the
  sidebar lists the sample notes; Welcome opens in Live Preview; typing "hello web" marks
  the tab unsaved and Ctrl+S clears it; the palette finds "Ideas"; Tasks, Calendar,
  Projects and Garden render; no console errors.

## Result

ksic runs in a browser tab on an in-memory vault. Release bundle 36 MB (11 MB gzipped).
Not verified: Firefox and Safari, real pointer, touch and IME input, load time. Nothing
persists across a reload yet (M34-005). Follow-ups: the wasm check in `check.sh` only runs
where `CC_wasm32_unknown_unknown` is set (dev shell, Linux CI).
