# D-0034: Remote sync is dormant until after v1

- Status: accepted; narrowed by D-0058 (Nextcloud and the web build are live again)
- Date: 2026-12-08
- Task: none (product scope change requested by the user)

## Context

M4 and M6 shipped CalDAV and vault sync (WebDAV/Nextcloud, Google Drive) with their own
settings, keyring secrets, OAuth flow and UI actions. v1 is the local editor: notes,
tasks, calendar and projects. Keeping remote sync wired in adds network, credential and
configuration surface that v1 does not need, and users can reach half-configured sync
actions before the editor is finished. The implementation stays useful as design
evidence for the post-v1 sync work.

## Decision

- `app-sync` and `app-calendar::caldav` stay in the workspace and keep their tests green,
  but they are dormant: no app entry point calls them.
- `settings.json` no longer accepts `caldav` or `sync`. Existing keys are reported as
  unknown and ignored; they never trigger a network call.
- The desktop app exposes no sync command, keybinding, palette row, menu entry, status
  message or CalDAV `s` key. Local calendar, vdir, ICS import/export and task/VTODO
  mapping are unchanged.
- `sic secret` stays because GitHub follow-ups still use the keyring. CalDAV, WebDAV and
  Google secret kinds remain available for the dormant code, but nothing in the app reads
  them today.
- D-0025, D-0026, D-0030, D-0031, D-0032 and D-0033 remain the design record for the
  dormant code. A future task re-enables sync by restoring settings, entry points and
  verification; it should re-read those decisions rather than redesigning from scratch.

## Consequences

Smaller v1 surface and no accidental network or keyring traffic. The dormant crates still
compile and are checked in CI, so they can rot slowly without breaking the app. Users who
already have `caldav` or `sync` in `settings.json` see an "ignoring unknown settings
fields" warning and keep their local vault. Re-enabling later costs the UI wiring and the
real-server verification again; the sync algorithm and protocol boundaries are preserved.
