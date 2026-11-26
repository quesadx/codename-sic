---
id: M4-009
title: Nextcloud verification and CalDAV collection discovery
phase: M4
status: done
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

- [x] Discovery resolves Nextcloud's well-known context path, principal and home set and
      returns the user's calendars with names.
- [x] An empty `caldav.calendar` syncs the only discovered calendar; several calendars
      produce an error naming them and write nothing.
- [x] Nextcloud two-way sync works: local create reaches the server, a remote edit reaches
      the vdir, and a no-op sync changes nothing.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-25 agent: `caldav::discover` follows `/.well-known/caldav`, the current-user
  principal and the calendar home set, then lists calendars through `FindCalendars`;
  display names fall back to the href and results are deduplicated and sorted.
  `CalDavConfig.calendar` may now be empty: `sync` discovers and uses the only calendar,
  or fails before writing with the available names. A configured path, or a server URL
  with a path, skips discovery. Settings accept a missing/empty calendar; a non-empty
  value must still be absolute. D-0026 records the policy.
- 2026-11-25 agent: `cargo test -p app-calendar` 55/55 (two new: calendar selection and
  name fallback), `cargo test -p app-runtime` 15/15 plus one ignored. `cargo fmt`,
  clippy `-D warnings` and `./scripts/check.sh` are green.
- 2026-11-25 agent: real Nextcloud 34.0.6 in Docker (`nextcloud:stable-apache`, SQLite,
  `127.0.0.1:8080`, admin/secret, trusted domain set via `occ`). The default
  `contact_birthdays` collection was deleted so the personal account had exactly one
  calendar. App launched under X11 with `env -u WAYLAND_DISPLAY`,
  `SIC_CONFIG_DIR=/tmp/opencode/m4-009-config` and `SIC_CALDAV_PASSWORD=secret`; the
  settings file named only `server` and `username`, no `calendar`.
  `/tmp/opencode/m4-009-calendar.png` shows the calendar view before sync. Pressing `s`
  discovered `/remote.php/dav/calendars/admin/personal/` and produced
  `/tmp/opencode/m4-009-pushed.png` (`1 pulled · 1 pushed`: the local event was uploaded,
  Nextcloud's example event was pulled). A conditional PUT changed the remote SUMMARY to
  "Nextcloud remote edit"; the next `s` produced `/tmp/opencode/m4-009-pulled.png`
  (`1 pulled · 0 pushed`) and the local file contains the new summary. A third sync gave
  `/tmp/opencode/m4-009-noop.png` (`0 pulled · 0 pushed`). Creating a second calendar
  (`MKCALENDAR .../work/`, display name `Work`) and pressing `s` produced
  `/tmp/opencode/m4-009-ambiguous.png`:
  `CalDAV discovery failed: the server reports 2 calendars (Personal, Work); set
  caldav.calendar to one of them`; the Work collection stayed empty and no local file
  changed.

## Result

CalDAV setup now starts from the server and username: discovery follows the well-known
redirect, resolves the principal and home set, and lists calendars with their display
names. An account with one calendar syncs without any path in settings; an account with
several gets a clear error naming them, and the user sets `caldav.calendar` to one.
Nextcloud 34.0.6 served as the real two-way test for the M4 gate: a discovered Personal
collection took the local create, returned a remote edit, and a repeated sync was a
no-op. D-0026 records the discovery fallbacks and the one-collection limit.

Follow-ups: a calendar picker instead of the error when several collections exist,
SRV/TXT discovery for hosts without a well-known redirect, caching the discovered path,
and the earlier D-0025 follow-ups (keyring password, timeouts/retries, periodic sync,
sync-token listing, conflict merge UI).
