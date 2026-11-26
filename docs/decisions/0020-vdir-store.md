# D-0020: vdir calendar store

- Status: accepted
- Date: 2026-11-25
- Task: M4-003

## Context

M4 needs local calendars before month/week views and the event editor can exist. Stack §6
picks the vdir layout: one `.ics` file per event or todo in a calendar folder. AGENTS.md
makes files the source of truth and requires atomic writes; a save must also keep the
properties the typed views do not decode (D-0018), including VTODO fields (D-0019).

The store is also the local shape CalDAV sync will mirror later, so resource names and
change detection have to be stable and explicit now.

## Decision

Add `app-calendar::store::CalendarStore`, one vdir collection per store:

- `open` and `create` take a folder, canonicalize it and reject a non-directory path.
  Discovery of multiple collections (`displayname`, `color`, subscriptions) is not part of
  this type.
- `list_calendars` returns sorted resource names. Only regular visible `.ics` files count;
  vdir metadata, dotfiles and temp files, other extensions, directories and symlinks are
  skipped. Non-UTF-8 names are skipped until paths leave `String`.
- `read_calendar` parses one resource and returns `StoredCalendar { name, calendar, hash }`
  where the hash is `blake3` of the exact bytes read. A malformed file reports its name and
  stays isolated from its siblings.
- A resource name is one relative, visible `.ics` file name. Absolute paths, traversal,
  separators and hidden names are rejected, and symlinked resources are rejected rather
  than followed.
- `create_calendar` writes through a same-directory temp file, syncs, then hard-links it to
  the target, which fails instead of replacing an existing file, and removes the temp name.
  `update_calendar` writes a temp file, syncs, copies existing permissions and renames over
  the target. `delete_calendar` removes only after the hash check. Create and update return
  the new hash.
- Update and delete require the hash from the last read. A mismatch returns
  `StoreError::Conflict` and leaves the file untouched; a missing file returns
  `StoreError::Missing`.
- Writes serialize the parsed `CalendarFile` rather than a typed view, so RRULE, EXDATE,
  VALARM, VTIMEZONE, VTODO and `X-` properties survive (D-0018).
- The caller chooses the resource name. The store does not derive `<uid>.ics`, so CalDAV
  can keep the server's href later without a rename.

A stale local write returns an error instead of writing a conflict copy: the newer on-disk
version is untouched and the caller still holds its edit in memory, while a second `.ics`
would be read by a CalDAV server as a separate event. Conflict copies are for the sync merge
task, where two stores both produced versions.

## Consequences

Month/week views list and read through this store; the editor reads, mutates the parsed
components and updates with the hash. CalDAV can map resource names and hashes to hrefs and
etags without changing the local layout.

The hash check and the rename are not atomic against a second process; the store assumes
one app writes a calendar folder at a time (`shortcut:` comment in the code). Multiple
collections, `displayname`/`color`, file watching and sync merging are later tasks.

Atomic create relies on hard links. Local Linux filesystems support them; if calendars must
live on a filesystem without hard links, revisit the create path before that becomes a
supported location.
