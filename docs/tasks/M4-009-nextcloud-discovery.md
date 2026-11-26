---
id: M4-009
title: Nextcloud verification and CalDAV collection discovery
phase: M4
status: doing
depends_on: [M4-008]
branch: task/M4-009-nextcloud-discovery
---

## Goal

Let a user configure only the CalDAV server and username, discover the calendars the
server offers through `.well-known`, the current-user principal and the calendar home
set, and sync one collection. Verify two-way sync against a real Nextcloud server, which
closes the M4 gate.

## Context

- Stack §6 (`libdav` 0.11.2 provides context-path, principal, home-set and calendar
  discovery) and §13 (`app-calendar` owns the CalDAV boundary).
- D-0025 (sync policy, one configured collection, no discovery yet).
- M4-008 provides `sync`, `CalDavConfig`, the state file and the UI command.
- M4 gate: two-way sync against local Radicale, then Nextcloud.

## Scope

In:

- `app-calendar/src/caldav.rs`:
  - `CalendarCollection { href, name }` and
    `discover(server, username, password) -> Result<Vec<CalendarCollection>, SyncError>`:
    resolve `/.well-known/caldav` (http or https, following redirects), the
    current-user principal, the calendar home set and `FindCalendars`. Only calendars are
    returned, sorted by name; the display name falls back to the href's last segment.
  - `CalDavConfig.calendar` may be empty: `sync` then discovers and uses the only
    calendar. Zero or several calendars fail with a message that lists the available
    names, so the user can set `caldav.calendar`. A configured path skips discovery.
- `app-runtime`: `settings.json` accepts `caldav.calendar` missing or empty; a non-empty
  value must still be an absolute path.
- Tests: calendar selection (zero, one, several with names in the message), name
  fallback, and settings parsing with a missing calendar.
- D-0026 records the discovery fallbacks and the one-collection limit.
- Real Nextcloud evidence: install Nextcloud in Docker, create a collection, configure
  only server/username, and demonstrate local -> remote, remote -> local, and no-op sync
  with discovery.

Out:

- Multiple calendars in the UI or in one sync (the error lists them; the user names one
  collection), SRV/TXT discovery, OAuth, keyring, subscriptions, iTIP, background or
  periodic sync, request timeouts/retries, conflict merging.

## Acceptance criteria

- [ ] Discovery resolves Nextcloud's well-known context path, principal and home set and
      returns the user's calendars with names.
- [ ] An empty `caldav.calendar` syncs the only discovered calendar; several calendars
      produce an error naming them and write nothing.
- [ ] Nextcloud two-way sync works: local create reaches the server, a remote edit reaches
      the vdir, and a no-op sync changes nothing.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-runtime
nix develop -c ./scripts/check.sh
```

Record the Docker Nextcloud setup, the settings file, the two-way commands and the UI or
log evidence in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M4 order as the Nextcloud verification and
  discovery task; branch `task/M4-009-nextcloud-discovery`.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
