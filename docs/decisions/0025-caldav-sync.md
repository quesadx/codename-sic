# D-0025: CalDAV two-way sync

- Status: accepted
- Date: 2026-11-25
- Task: M4-008

## Context

Stack §6 selects `libdav` for CalDAV and keeps the local store in vdir form one resource
per event/todo (D-0020). The M4 gate needs two-way sync against local Radicale before
Nextcloud. The app has no async runtime outside GPUI's executor, no keyring yet (M6), and
files remain the source of truth: a sync may not silently lose a local or remote edit.

## Decision

- `app-calendar::caldav` owns the protocol and the merge plan. It uses `libdav` over
  `hyper-util` plus `hyper-rustls` with the `ring` provider and native roots. `http` and
  `https` both work; a missing username sends no `Authorization` header.
- The configured collection is a server origin (`http://127.0.0.1:5232`) plus an absolute
  collection path (`/test/calendar/`). There is no `.well-known`, principal, home-set or
  multi-calendar discovery yet; the user names the collection.
- Credentials: username and collection live in `settings.json`; the password comes from
  `SIC_CALDAV_PASSWORD`. No password is stored in settings, logs or the repository. A
  keyring-backed secret arrives with M6.
- One `calendar-query` fetches every remote resource and ETag. The planner pairs a remote
  href with a local file by href basename; on a first sync (or after an unreadable state)
  it also pairs by UID so the same event under two names does not duplicate. Resources
  with unsafe href names use the UID-derived name from D-0024.
- `<calendar>/.caldav.json` records the server + collection key and
  `href -> { local, etag, hash }`. It is written with a same-directory temp file, sync
  and rename. The state is a cache, not the source of truth: a missing, invalid or
  other-collection state forces a full reconcile from local files and the server, and a
  full reconcile never deletes anything.
- Change attribution is ETag plus blake3 of the exact local bytes. Local-only changes
  create (or conditionally update) a remote resource; remote-only changes overwrite the
  local file only through the store's hash check. Deletes propagate only when the other
  side is unchanged.
- Both-sides edits write the local bytes to `<calendar>/conflicts/<timestamp>-<attempt>-<name>`
  before pulling the remote version. The conflict folder is outside the vdir collection,
  so it is not uploaded, parsed or listed by the calendar. If the copy cannot be written,
  the resource is left untouched and reported.
- A local edit whose conditional write loses an ETag race is reported and left local; the
  next sync retries or turns it into a conflict copy. A remote delete against an edited
  local file is re-uploaded instead of discarding the edit.
- Per-resource read, parse or store failures become report warnings; the rest still
  sync. A failed initial fetch or state write fails the whole sync.
- `app-ui` adds "Sync calendar" and `s`; sync runs off the UI thread, reloads the view and
  shows pulled/pushed/deleted/conflict counts or the error. It creates the calendar folder
  on the first sync.

## Consequences

The local vdir remains usable by other tools and is still the source of truth. ETags make
lost updates detectable, and conflict copies keep both versions. `sync` blocks on a
private current-thread tokio runtime; the UI runs it in the background executor, so the
main thread never waits on the network. There is no request timeout or retry yet, so a
hung server hangs that background task until the connection fails. Basic auth over plain
`http` is only acceptable for loopback or a trusted local network; use `https` for
anything else because the password travels in clear text.

Discovery, multiple collections, OAuth, keyring storage, periodic background sync, iTIP,
subscriptions and conflict merging remain later work. Nextcloud is a separate verification
task; the same client and policy should work there.

Shortcuts to upgrade: request timeouts and bounded retries when real servers are slow,
sync-token incremental listing when a collection is large enough that fetching every body
is wasteful, and a merge view when conflict copies become common.
