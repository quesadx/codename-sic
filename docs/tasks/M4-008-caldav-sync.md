---
id: M4-008
title: CalDAV two-way sync
phase: M4
status: doing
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

- [ ] A local create/edit/delete reaches Radicale; a remote create/edit/delete reaches
      the vdir, and a no-op sync uploads and writes nothing.
- [ ] Both-sides edits leave a conflict copy with the local bytes and pull the remote
      version; no path overwrites without a copy; conditional writes use ETags.
- [ ] State survives restarts, an invalid state never deletes files, and one malformed
      resource is reported without stopping the rest.
- [ ] The palette command and `s` sync the configured calendar, show counts, reload the
      view, and report a missing configuration or server error without writing.
- [ ] Real two-way sync demonstrated against a local Radicale instance.
- [ ] `./scripts/check.sh` passes and `cargo deny` accepts the new dependencies.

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

## Result
