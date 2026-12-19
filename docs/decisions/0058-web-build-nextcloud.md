# D-0058: ksic in the browser, and Nextcloud wakes up

- Status: accepted; Nextcloud, proxy, credential and desktop-sync clauses superseded by D-0072
- Date: 2026-12-15
- Task: M34-001

## Context

GPUI and `gpui-kit` 0.13.0 (already pinned) render in the browser: `wasm32-unknown-unknown`,
WebGPU with a WebGL2 fallback, one `<canvas>`. The user wants the same app, ported nearly
1:1, to open a vault that is synced to Nextcloud from a browser, and the desktop app to
sync with Nextcloud too. This partly reverses D-0034. In a trial `cargo check -p app-ui
--target wasm32-unknown-unknown`, everything compiled except `rusqlite`, `git2`, `notify`,
`notify-rust`, `tracing-appender` and `wasm_thread`. That run also showed three blockers:

- **Toolchain.** `wasm_thread` needs nightly. It comes only from `gpui-kit`'s default
  `web-threads` feature, so the web build turns default features off and stays on
  stable 1.100.
- **Files.** The crates make about 460 `std::fs` calls (about 20 functions plus `File`,
  `OpenOptions`, `Metadata` and `read_dir`). On `wasm32-unknown-unknown` these compile
  but fail at run time.
- **CORS.** Nextcloud's WebDAV does not answer cross-origin browser requests by default.

## Decision

- **One file seam, not a storage rewrite.** `app_core::fs` mirrors the subset of
  `std::fs` that we use. On desktop it is `pub use std::fs::*`. Every crate that runs on web imports it
  instead of `std::fs`, which is a mechanical change with no change in behaviour. On wasm it is an
  in-memory tree: the vault is downloaded over WebDAV when it opens, and each write updates memory, then
  queues a conditional PUT (`If-Match`/`If-None-Match: *`, the D-0030 rules). Markdown
  vaults are small, so holding the whole vault in memory is acceptable.
  `shortcut: whole vault in memory, page files in when a vault outgrows browser memory`.
- **Same app, new entry point.** A new `app-web` crate (`cdylib`, `wasm-bindgen`
  `run()`) opens the existing `app-ui` workspace in the single GPUI web window. On wasm,
  `app-ui` uses `gpui-kit` with `default-features = false` (no `web-threads`, no
  `x11`). Desktop-only pieces are behind `cfg(not(target_family = "wasm"))`: git
  (`git2`), the file watcher, OS notifications, file logging, the keyring, native folder
  pickers. Everything else, including the SQLite index (in memory on web), runs in the
  browser.
- **The browser only talks to its own origin.** The web client sends WebDAV to a path on
  the origin that served it, never to another domain. Two ways to deploy it, with the
  same client code:
  1. Static files on the Nextcloud domain (a reverse-proxy path such as `/ksic/`). No server code.
  2. `ksic serve`: one native command that serves the bundle and forwards `/dav/` to a
     configured Nextcloud. This works for hosted Nextcloud that the user cannot configure. It
     only passes requests through and stores nothing; credentials travel only in each request's `Authorization` header.
  Neither way needs CORS, and the proxy can sit behind any load balancer.
- **Web credentials live in memory only.** The user types the Nextcloud user and app password once per
  tab. Nothing is written to `localStorage`, cookies or IndexedDB.
- **Desktop Nextcloud sync wakes up.** `app-sync`'s WebDAV mirror (D-0030, D-0031),
  its settings and its keyring secret (D-0032) return for Nextcloud only. CalDAV and
  Google Drive stay dormant under D-0034.
- **Build tooling.** The dev shell adds `wasm-bindgen-cli` (pinned to the locked
  `wasm-bindgen`). `scripts/check.sh` adds `cargo check --target wasm32-unknown-unknown`
  for `app-web`, so the web build cannot silently break.

## Consequences

The UI code is shared and only the entry point and the platform edges differ. Every future
`std::fs` call must go through `app_core::fs`, or the web build breaks at run time
instead of at compile time. A grep in `scripts/check.sh` enforces this (a clippy
`disallowed-methods` rule cannot tell the desktop re-export from `std::fs` itself). Git panes, notifications and the file watcher are missing on web; another tab
or device editing the same vault is noticed on the next open, not live. Upstream says
the GPUI web target is "showcase only", so browser input, IME, fonts and first-load size
must be checked by hand. D-0034 now covers only CalDAV and Google Drive.
