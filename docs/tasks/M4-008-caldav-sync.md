---
id: M4-008
title: CalDAV two-way sync
phase: M4
status: done
depends_on: [M4-003]
branch: task/M4-008-caldav-sync
---

## Goal

Sync the local vdir collection with a standard CalDAV server in both directions, using
`libdav` for the protocol and the existing `CalendarStore` for local files. Radicale is
the first server; a later task verifies Nextcloud. The sync must never overwrite an
unrelated local or remote edit: a conflict leaves a conflict copy and pulls the remote
side.

## Context

- Stack §6 (`libdav` `0.11.2` for CalDAV, one TLS stack: rustls + ring) and §13
  (`app-calendar` owns the CalDAV boundary).
- D-0020 (vdir names and hashes map to hrefs/etags), D-0022 (event writes mutate parsed
  components), D-0024 (same group-by-UID shape for server resources).
- M4-003 provides `CalendarStore`; M4-001 keeps unknown properties through a round-trip.
- M4 gate: two-way sync against local Radicale, then Nextcloud.

## Scope

In:

- `app-calendar/src/caldav.rs`:
  - `CalDavConfig { server, calendar, username }`; no password field. `sync(store,
    config, password) -> Result<SyncReport, SyncError>`.
  - A `libdav` WebDAV client over `hyper-util` + `hyper-rustls` with the `ring`
    provider. Basic auth is set from `username`/`password`; `http` and `https` both
    work. Missing credentials send no `Authorization` header.
  - One `calendar-query` fetches every remote resource and its ETag. The state file
    `<calendar>/.caldav.json` maps href to local name, ETag and blake3 hash, and is
    written atomically. A missing or invalid state falls back to a full reconcile and
    never deletes from an unknown baseline.
  - Local creates upload; local edits update with `If-Match`; local deletes delete with
    `If-Match`. Remote creates pull; remote edits overwrite only when the local hash is
    unchanged; remote deletes remove only when the local hash is unchanged.
  - A both-sides edit writes the local bytes to `<calendar>/conflicts/` (never inside
    the vdir collection), then pulls the remote version. A failed conflict copy aborts
    that resource instead of overwriting. A local edit during a remote delete is
    re-uploaded. Remote resources without a safe `.ics` name use the UID-derived name
    and a colliding name gets a numeric suffix.
  - Malformed or unreadable remote/local resources become report warnings and are left
    untouched; one bad resource does not stop the rest. The report counts pulled,
    pushed, deleted on each side, conflicts and warnings.
- `app-runtime`: `settings.json` gains an optional `caldav` object (`server`,
  `calendar`, `username`). The password is read from `SIC_CALDAV_PASSWORD`, never from
  settings or logs.
- `app-ui`: "Sync calendar" command and calendar key `s`; reads the configured server,
  runs sync off the UI thread, reloads the view and shows counts or the error. The
  calendar header shows "Syncing…" while a sync runs.
- Tests: fake `Remote` for every direction, ETag precondition failures, conflict copy,
  initial adoption, state round-trip and unsafe names; `app-runtime` settings parsing;
  UI command list and the unconfigured message.
- D-0025 records the sync policy, state file, credential limit and conflict behaviour.

Out:

- Discovery (`.well-known`, principal, home-set), multiple calendars, OAuth, keyring,
  subscriptions, iTIP/scheduling, background/periodic sync, retries and timeouts,
  Nextcloud (separate task), conflict merging (copies only), server-side collection
  creation (<calendar> must exist; the task creates it manually for the test).

## Acceptance criteria

- [x] A local create/edit/delete reaches Radicale; a remote create/edit/delete reaches
      the vdir, and a no-op sync uploads and writes nothing.
- [x] Both-sides edits leave a conflict copy with the local bytes and pull the remote
      version; no path overwrites without a copy; conditional writes use ETags.
- [x] State survives restarts, an invalid state never deletes files, and one malformed
      resource is reported without stopping the rest.
- [x] The palette command and `s` sync the configured calendar, show counts, reload the
      view, and report a missing configuration or server error without writing.
- [x] Real two-way sync demonstrated against a local Radicale instance.
- [x] `./scripts/check.sh` passes and `cargo deny` accepts the new dependencies.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-runtime
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Record the Radicale setup, the two-way commands and the UI evidence in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M4 order as the CalDAV task; branch
  `task/M4-008-caldav-sync`.
- 2026-11-25 agent: added `app-calendar/src/caldav.rs` with `CalDavConfig`, `sync` and
  `SyncReport`. `libdav` runs over a `hyper-util` client with `hyper-rustls` and the
  `ring` provider; basic auth is one optional header. One `calendar-query` fetches all
  resources and ETags. `.caldav.json` stores the server/collection key plus
  `href -> {local, etag, hash}` atomically, and a missing/invalid/other-collection state
  reconciles from scratch without deleting. Pairing is by href name, then by UID for an
  untracked local; duplicate local UIDs are reported instead of stealing the tracked
  entry. Remote writes use `If-Match`/`If-None-Match`, local overwrites and deletes use
  the store hash. A both-sides edit writes the local bytes to
  `<calendar>/conflicts/<stamp>-<n>-<name>` before pulling the remote version. D-0025
  records the policy.
- 2026-11-25 agent: `settings.json` gains an optional `caldav { server, calendar,
  username }`; the password comes from `SIC_CALDAV_PASSWORD`. `app-ui` adds "Sync
  calendar" and calendar key `s`, runs the sync in the background executor, shows
  "Syncing…", then reloads the calendar and reports pulled/pushed/deleted/conflict
  counts or the error under the header.
- 2026-11-25 agent: tests pass: `cargo test -p app-calendar` 53/53 with eleven CalDAV
  planner tests (pull, push and no-op, one-sided edits, both-side deletes, conflict copy,
  UID pairing, duplicate UID, invalid/other-collection state, malformed local resource,
  unsafe href name, stale conditional write); `cargo test -p app-runtime` 15/15 plus one
  manual ignored test; `cargo test -p app-ui` 60/60 with the new unconfigured-sync test.
  `cargo fmt`, clippy `-D warnings` and `./scripts/check.sh` are green; `cargo deny`
  reports only the pre-existing duplicate/unmaintained warnings.
- 2026-11-25 agent: real Radicale 3.8.3 evidence on `127.0.0.1:5232`, collection
  `/test/calendar/`, basic auth `test`/`secret`, password supplied through
  `SIC_CALDAV_PASSWORD`. Setup was a temp Radicale config with
  `htpasswd_encryption = plain`, an `MKCALENDAR` with curl, and
  `SIC_CONFIG_DIR=/tmp/opencode/m4-008-config` pointing at a settings file. Under X11 on
  the XWayland display with `WAYLAND_DISPLAY` unset, `xdotool` opened the palette,
  selected "Toggle calendar" and sent `s`. Evidence:
  `/tmp/opencode/m4-008-synced.png` (local event pushed, `0 pulled · 1 pushed`),
  `/tmp/opencode/m4-008-pulled.png` (remote edit pulled, `1 pulled · 0 pushed`),
  `/tmp/opencode/m4-008-conflict.png` (both sides edited: remote shown, local copy under
  `calendar/conflicts/`, `1 conflict copy · 1 warning`),
  `/tmp/opencode/m4-008-remote-delete.png` and `/tmp/opencode/m4-008-local-delete.png`
  (deletes both ways; curl GET went 200 -> 404), `/tmp/opencode/m4-008-noop.png`
  (`0 pulled · 0 pushed`), `/tmp/opencode/m4-008-auth-error.png` (missing password:
  `401 Unauthorized` under the header, no files written), and
  `/tmp/opencode/m4-008-final.png` (fresh run: `1 pulled · 1 pushed`, both events in the
  month grid; state contains the collection key and both ETags).

## Result

The calendar now syncs both ways with a standard CalDAV server. Local creates, edits and
deletes become conditional PUT/DELETE requests; remote changes are pulled only through
the store's hash check; and a both-sides edit keeps the local bytes in `calendar/conflicts/`
before the remote version replaces the working file. The `.caldav.json` state is a
rebuildable cache keyed to one collection, so a restart or a changed/invalid state
reconciles safely instead of deleting. The palette command and `s` make the operation
reachable with a typed configuration, and Radicale served as the real two-way test.

Follow-ups: Nextcloud verification (the next M4 task), `.well-known` discovery and
multiple collections, a keyring-backed password (M6) and removal of the environment
variable, request timeouts/retries, periodic background sync, sync-token incremental
listing for large collections, and merge/conflict UI if conflict copies become common.
