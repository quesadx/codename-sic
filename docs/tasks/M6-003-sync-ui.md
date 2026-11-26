---
id: M6-003
title: Sync settings, action and Nextcloud gate
phase: M6
status: done
depends_on: [M6-002]
branch: task/M6-003-sync-ui
---

## Goal

Make vault sync usable from the app: validated WebDAV settings, a keyboard action that
runs off the UI thread, a clear result notice, and a real two-way sync against
Nextcloud that proves the M6 gate with no data loss.

## Context

- M6-002 provides `sync_vault`; M6-001 the WebDAV store. This task wires them into
  `app-runtime` settings and `app-ui`, following the CalDAV sync and follow-up refresh
  patterns (`background_spawn`, busy flag, notice, palette command).
- M4-009's Nextcloud container and M5-005's X11 screenshot workflow are the evidence
  recipe.
- Password comes from `SIC_WEBDAV_PASSWORD` until M6-004 adds the keyring.

## Scope

In:

- `app-runtime::Settings`: `sync: Option<Sync>` with `provider` (only `webdav` now),
  `endpoint`, `root`, `username`. Validation: provider known, endpoint `http(s)://`
  with a host, root has no `..` or leading `/`, username optional. Missing or invalid
  sync settings warn and leave the app usable; never store a password.
- `app-ui`: action `sync::SyncVault` (default `ctrl-shift-y`), a palette command and a
  configurable keymap entry. The action:
  - refuses with a notice when sync is not configured, when another sync is running,
    or when the active editor buffer is dirty ("save before syncing");
  - runs `WebDavStore::open` + `sync_vault` on a background task;
  - shows pulled, pushed, merged, conflicts, deleted and warning counts, and leaves
    conflicts visible in the note list;
  - refreshes the note list/active note from disk after a pull so the editor never
    shows bytes that a pull just replaced (an open note that changed on disk is
    reloaded only from a clean buffer).
- Sidebar: one compact last-sync line (time and result) when sync is configured.
- Tests: settings parsing/validation and unknown provider; missing config and dirty
  buffer refusal; notice formatting for success, conflicts and errors; a fake
  `RemoteStore` drives one end-to-end UI sync without network; a pull of the open note
  only reloads a clean buffer.
- Real Nextcloud: Docker `nextcloud:stable-apache` on `127.0.0.1:8080`, a WebDAV folder
  (or a dedicated app password user), `SIC_CONFIG_DIR` with sync settings and
  `SIC_WEBDAV_PASSWORD`. Capture under X11:
  - a local note appears on the remote after the action;
  - a remote edit is pulled;
  - a local edit is pushed;
  - both sides edited produces one conflict copy and keeps both versions;
  - deleting a local note removes the remote file; deleting a remote file keeps the
    local note with a warning;
  - a repeated sync is a no-op.
- No new dependency is expected; if one is needed, add a decision record first.

Out:

- Background/periodic sync, watcher-triggered sync, conflict resolution UI.
- Keyring storage (M6-004); Drive and OAuth (M6-005).
- Attachments and non-Markdown files.

## Acceptance criteria

- [x] Valid settings create a store; missing/invalid settings and a dirty buffer
      produce clear notices and start nothing.
- [x] The action runs off the UI thread, reports counts and errors, and cannot run
      twice concurrently.
- [x] A pulled note is reflected in the editor and note list without losing an unsaved
      buffer.
- [x] Real Nextcloud two-way create/edit/pull/push/no-op and both-sided conflict are
      recorded with screenshots and exact file bytes.
- [x] Remote deletion keeps the local note; local deletion removes the remote file only
      when unchanged.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-runtime
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m6-003-config SIC_WEBDAV_PASSWORD=... \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m6-003-vault
nix develop -c ./scripts/check.sh
```

Record the settings file, each scenario's before/after bytes and the screenshot paths in
the log. The Nextcloud run is the M6 gate evidence.

## Log

- 2026-11-26 agent: cut from the PLAN M6 order as the sync UI and gate task.
- 2026-11-26 agent: started on branch `task/M6-003-sync-ui`.
- 2026-11-26 agent: `app-runtime` settings gain `sync: Option<Sync>` with a
  `SyncProvider` (only `webdav`), `endpoint`, `root` and optional `username`. An unknown
  provider, endpoint without `http(s)://` authority, or a root with `..`, a leading or
  trailing slash, a backslash or an empty segment warns and drops only the sync block;
  vault/theme/caldav keep loading. No password field exists. `app-ui` gains the
  `sync::SyncVault` action (default `ctrl-shift-y`, keymap-configurable), the
  "Sync vault" palette command, a sidebar line, and a background task that opens the
  persistent index at `AppPaths::index_path(vault)` and runs `WebDavStore::open` +
  `sync_vault`. Refusals: not configured, already syncing, no vault, no sync state, or
  a dirty buffer ("save before syncing"). The result line shows time plus pulled,
  pushed, merged, conflicts, deleted and warning counts. After success it re-lists the
  vault and reloads the open note only when the buffer is clean.
- 2026-11-26 agent: tests. `app-runtime` covers a valid WebDAV block with username and
  an ignored `password` key, unknown provider, non-HTTP endpoints, credentials in the
  URL, and absolute/dot/trailing-slash roots; the theme still loads when sync is
  dropped (`cargo test -p app-runtime`: 16 passed, 1 ignored). `app-ui` adds a
  deliberate-error notice case, missing-config and dirty/running refusals, a fake
  `RemoteStore` end-to-end sync (local note to remote, remote note pulled, second run a
  no-op) and a clean/dirty open-note refresh check. The command palette test now
  includes "Sync vault"; all 77 `app-ui` tests pass.
- 2026-11-26 agent: real Nextcloud 34.0.6 Docker container
  (`nextcloud:stable-apache`, SQLite via `SQLITE_DATABASE=nextcloud`, admin/secret,
  `127.0.0.1:8080`, trusted domain `127.0.0.1`), WebDAV root `sic` created with MKCOL.
  Settings at `/tmp/opencode/sic-m6-003-config/settings.json`:
  `{"vault":"/tmp/opencode/sic-m6-003-vault","sync":{"provider":"webdav",
  "endpoint":"http://127.0.0.1:8080/remote.php/dav/files/admin","root":"sic",
  "username":"admin"}}`; password came from `SIC_WEBDAV_PASSWORD=secret`. The app ran
  under X11 (`env -u WAYLAND_DISPLAY`, `SIC_CONFIG_DIR/DATA_DIR/STATE_DIR` under
  `/tmp/opencode`). Scenarios:
  - First sync: local `conflict.md` `base\n`, `keep.md` `# Keep\n`, `local.md`
    `# Local\n\ncreated here\n` appeared remotely byte-for-byte; the sidebar showed
    `Synced 03:49 · 0 pulled · 3 pushed · 0 merged · 0 conflicts · 0 deleted · 0 warnings`
    (`/tmp/opencode/m6-003-after-first-key.png`).
  - Remote edit: `keep.md` was PUT as `# Keep\n\nremote edit\n`; sync pulled it locally
    and showed `1 pulled · 0 pushed · …` (`/tmp/opencode/m6-003-pulled.png`).
  - Local edit: `local.md` was written as `# Local\n\nlocal edit\n`; sync pushed it and
    the remote GET returned the same bytes (`/tmp/opencode/m6-003-pushed.png`).
  - Both edited: local `conflict.md` `local\n`, remote `remote\n`; sync kept the local
    note `local\n`, pushed it to the remote, wrote exactly `remote\n` to
    `conflict (conflict copy 20261126-035322).md`, and the note list showed the copy;
    sidebar `0 pulled · 0 pushed · 0 merged · 1 conflicts · 0 deleted · 1 warnings`
    (`/tmp/opencode/m6-003-conflict.png`).
  - Local delete: removing `keep.md` deleted the remote file (GET 404) only because its
    ETag had not changed; sidebar `1 deleted` (`/tmp/opencode/m6-003-local-delete.png`).
    The conflict copy was uploaded on that next run, as D-0031 intends.
  - Remote delete: deleting remote `local.md` (DELETE 204) kept local
    `# Local\n\nlocal edit\n`, GET 404, sidebar `0 pulled · 0 pushed · 0 merged ·
    0 conflicts · 0 deleted · 1 warnings` (`/tmp/opencode/m6-003-remote-delete.png`).
  - Repeat: the re-upload after the remote-delete state drop was followed by a clean run
    with all counts zero (`/tmp/opencode/m6-003-noop.png`).
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy `-D warnings`, 269
  nextest tests with 3 skipped, doctests, machete, deny, audit (10 allowed unmaintained
  warnings), task board and dependency policy. `Cargo.lock` only gains the existing
  `app-sync` path dependency for `app-ui`; no external dependency is added and no
  `openssl-sys`/`aws-lc-sys` appears in the tree.

## Result

Vault sync is usable from the app. `settings.json` validates a WebDAV endpoint, root
and optional username; bad configurations warn and leave the rest of the settings
working, and passwords stay out of config and come from `SIC_WEBDAV_PASSWORD`. The
`sync::SyncVault` action (`ctrl-shift-y`, palette "Sync vault") refuses with a notice
when unconfigured, busy or dirty, runs the WebDAV store and `sync_vault` on a background
task against the persistent per-vault index, reports pulled/pushed/merged/conflicts/
deleted/warnings with the time in one sidebar line, and reloads the note list plus the
open note only from a clean buffer. D-0031's sync semantics were exercised unchanged
against Nextcloud 34.0.6: create, remote pull, local push, conflict copy, local delete,
remote-delete safety and a no-op repeat all matched the recorded bytes and screenshots.

Evidence: the settings and fake-store tests above, `/tmp/opencode/m6-003-*.png`
(`initial`, `after-first-key`, `pulled`, `pushed`, `conflict`, `local-delete`,
`remote-delete`, `noop`), and `./scripts/check.sh` green.

Follow-ups: conflict resolution UI, periodic/watcher-triggered sync, keyring password
storage (M6-004), Drive/OAuth (M6-005). The sync line stays the only result surface;
warning details are only in the counts, so a details view remains follow-up work.
