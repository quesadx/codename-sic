# D-0026: CalDAV collection discovery

- Status: accepted
- Date: 2026-11-25
- Task: M4-009

## Context

D-0025 syncs exactly one collection whose absolute path the user configures. Nextcloud
serves CalDAV under `/remote.php/dav/calendars/<user>/<calendar>/`, which users do not
usually know, and a server can expose several calendars. The M4 gate names Nextcloud, so
the configured server must work without hand-written paths where possible.

## Decision

- `app-calendar::caldav::discover` follows `/.well-known/caldav` with up to five
  redirects, then resolves `DAV:current-user-principal`, the CalDAV calendar home set and
  the calendars below it. It returns each calendar's absolute path and display name,
  sorted by name; a missing display name falls back to the last path segment.
- The well-known step runs only when the configured server has no path. If the user
  supplies a path (for example `https://cloud.example.com/remote.php/dav/`), it is used as
  the DAV context directly. This keeps servers without a well-known redirect working.
- `CalDavConfig.calendar` may be empty. A sync then discovers the calendars and uses the
  only one. Zero calendars, or several, fail before any local write with a message that
  lists the available names; the user then sets `caldav.calendar` to one of them. There is
  still exactly one synced collection per settings entry.
- Discovery uses the same basic-auth client as sync and the same error type. Discovery
  failures never create, edit or delete local files.

## Consequences

A Nextcloud user can configure `server` and `username` only, and the password stays in
`SIC_CALDAV_PASSWORD`. Servers exposing more than one calendar need one explicit path;
a multi-calendar picker remains future work. Discovery adds one or two requests to the
first sync of an unconfigured collection and nothing when `calendar` is set.

Shortcuts to upgrade: a calendar picker when several collections are common, SRV/TXT
lookup for hosts without a well-known redirect, and caching the discovered path if the
extra round trips become noticeable.
