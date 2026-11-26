# D-0024: ICS import and export

- Status: accepted
- Date: 2026-11-26
- Task: M4-007

## Context

PRODUCT and stack §6/§10 ask for ICS import/export on top of the local vdir calendar.
D-0020 stores one resource per event/todo, and D-0018 requires parsed components to keep
properties the typed views do not model. An imported `.ics` can hold many VEVENT/VTODO
components plus `VTIMEZONE` definitions, while the collection and future CalDAV sync
expect one resource per UID.

## Decision

- `app-calendar` owns the transfer in `transfer.rs`; `app-ui` only asks for a path.
- Import parses the whole file before writing anything. Top-level VEVENT and VTODO
  components are grouped by `(type, UID)`, so a recurrence master and its exceptions land
  in one resource. Each group is cloned, not rebuilt, so RRULE, EXDATE, VALARM, unknown
  properties and vendor data survive. Every `VTIMEZONE` in the source is copied into each
  created resource; timestamp references are not tracked.
- Import is additive. A UID already present in the collection is skipped and reported;
  it is never updated or duplicated. A component without a UID is skipped. Other
  top-level component types (VJOURNAL, VFREEBUSY, ...) are ignored.
- Resource names are the UID with every character outside `[A-Za-z0-9._@-]` replaced by
  `-`, trimmed of leading/trailing dots and dashes, capped at 80 characters, then `.ics`.
  An occupied name gets `-2`, `-3`, … so a different UID never overwrites a file. Creation
  uses the store's atomic create-new path.
- A malformed source fails the import with no writes. A malformed sibling resource or a
  per-resource write failure becomes a report warning; the remaining groups still import.
- Export merges every readable resource's VEVENT/VTODO into a fresh `VCALENDAR` with
  `VERSION:2.0` and the sic PRODID. `VTIMEZONE` is deduplicated by TZID. Collection-level
  properties such as `X-WR-CALNAME` and non-event components are not carried over.
  Unreadable resources are warned about and left out; the rest export.
- The export file is written through the same temp-file plus hard-link path as the store,
  so it is never created if the destination exists. A destination whose parent is the
  collection folder is refused, because reading it back would duplicate every event.
- `app-ui` exposes "Import ICS" and "Export ICS" in the command palette and `i`/`e` in
  the calendar. Both use the one-line prompt; the typed path is used as-is (absolute or
  relative to the process). Success updates the calendar and shows the count under its
  header; failures stay in the prompt. After import the calendar reloads; after export it
  does not need to. No native file picker is added.

## Consequences

Import cannot update an existing event or merge a newer copy; the user must delete the
old resource first. Re-importing the same file after deleting some resources only adds the
missing ones. Timezone definitions are duplicated per resource when a source has many
components, which is valid but a little redundant. Export is a snapshot and never writes
back into the collection, so a normalised export does not replace the stored files. iTIP
`METHOD` semantics, webcal subscriptions, multiple collections and CalDAV remain later
work; CalDAV can reuse the same group-by-UID shape for server resources.

Shortcuts to upgrade: update-on-import or conflict copies when a UID exists, per-resource
timezone filtering when imported files carry many zones, and a native file picker if
typing paths proves too slow.
