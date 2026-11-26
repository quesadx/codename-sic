---
id: M6-003
title: Sync settings, action and Nextcloud gate
phase: M6
status: doing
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

- [ ] Valid settings create a store; missing/invalid settings and a dirty buffer
      produce clear notices and start nothing.
- [ ] The action runs off the UI thread, reports counts and errors, and cannot run
      twice concurrently.
- [ ] A pulled note is reflected in the editor and note list without losing an unsaved
      buffer.
- [ ] Real Nextcloud two-way create/edit/pull/push/no-op and both-sided conflict are
      recorded with screenshots and exact file bytes.
- [ ] Remote deletion keeps the local note; local deletion removes the remote file only
      when unchanged.
- [ ] `./scripts/check.sh` passes.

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

## Result

TBD.
