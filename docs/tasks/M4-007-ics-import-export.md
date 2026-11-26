---
id: M4-007
title: ICS import and export
phase: M4
status: done
depends_on: [M4-003]
branch: task/M4-007-ics-import-export
---

## Goal

Move a whole calendar in and out of the vdir collection as one `.ics` file. Import
splits a multi-component calendar into vdir resources without overwriting anything;
export merges the collection back into one calendar file. This is the local ICS feature
named in PRODUCT and stack §6/§10, before subscriptions and CalDAV.

## Context

- Stack §6 (`calcard` for iCalendar parse/generate, vdir one resource per event/todo) and
  §10 (`.ics` export/import through `calcard`).
- PRODUCT: calendar ICS import/export in v0.2.
- D-0020 (vdir resources, atomic create that never replaces), D-0022 (fixed
  `<vault>/calendar`, event editor).
- M4-003 provides `CalendarStore`; M4-001 keeps unknown components and properties in
  each parsed file.

## Scope

In:

- `app-calendar/src/transfer.rs`:
  - `import_file(store, path) -> Result<ImportReport, TransferError>` parses one
    `.ics` file and writes one resource per `(component type, UID)` group. Recurrence
    master and exception components with the same UID stay in one resource; VTODO is
    imported beside VEVENT. `VTIMEZONE` components from the source are copied into every
    imported resource, and unknown properties and nested components (`VALARM`, `EXDATE`,
    `RRULE`, X- properties) survive through component cloning.
  - Resource names derive from the UID: non-ASCII-alphanumeric characters become `-`,
    the stem is capped at 80 characters, and an occupied name gets `-2`, `-3`, … so a
    different UID never overwrites an existing file. A UID already present in the
    collection is skipped, not duplicated.
  - A VEVENT/VTODO without UID is skipped with a report entry; other top-level component
    types are ignored. A malformed source file fails the import and writes nothing.
  - Read failures of existing resources and per-resource create failures become report
    warnings while the remaining groups still import.
  - `export_file(store, path) -> Result<ExportReport, TransferError>` merges every
    readable VEVENT/VTODO into one new `VCALENDAR`, deduplicates `VTIMEZONE` by `TZID`,
    and writes the file atomically with create-new semantics. An existing destination,
    or a destination inside the calendar folder, is refused and left untouched.
  - `ImportReport`/`ExportReport` carry component counts, skipped UIDs and warnings.
- `app-ui`: command palette entries "Import ICS" and "Export ICS", plus calendar keys
  `i` and `e`, open a one-line path prompt. Import creates `<vault>/calendar` if needed,
  reloads the calendar and shows a count under the header; export reports its path.
  Failures stay in the prompt; nothing is written before validation.
- Tests in `app-calendar` for split/grouping, timezone and property preservation,
  duplicate skip, name collisions, malformed input, export merge and no-overwrite.
  `app-ui` tests for both prompts against a fixture vault and the command list.
- D-0024 records the transfer policy and its limits.

Out:

- File picker or drag-and-drop, importing only selected events, merging or updating an
  existing UID, overwriting the export destination, METHOD/iTIP scheduling messages,
  webcal/URL subscriptions, VTODO UI, multiple collections and CalDAV.
- Recurrence expansion; occurrences are exported as their stored master/exception
  components.

## Acceptance criteria

- [x] Importing a multi-event `.ics` writes vdir resources grouped by UID, preserves
      VTIMEZONE, recurrence, alarms and unknown properties, and never overwrites or
      duplicates an existing UID.
- [x] Import reports UID-less components and malformed sibling resources without losing
      the groups that did import; a malformed input file writes nothing.
- [x] Export merges all readable events/todos into one calendar with one copy per
      timezone, and refuses an existing file or a path inside the calendar folder.
- [x] The command palette and calendar keys `i`/`e` import and export by typed path, and
      the calendar shows the result or the error.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Record the import/export UI flow and any X11 evidence in the log.

## Log

- 2026-11-26 agent: cut from the PLAN M4 order as the ICS import/export task; started on
  branch `task/M4-007-ics-import-export`.
- 2026-11-26 agent: added `app-calendar/src/transfer.rs`. `import_file` parses the source
  once, groups top-level VEVENT/VTODO by `(type, UID)`, copies all source VTIMEZONEs and
  writes one atomic create-new resource per group. Existing UIDs are skipped, UID-less
  components are reported, and component cloning keeps RRULE, EXDATE, VALARM and unknown
  properties. Names are UID-derived, trimmed to 80 characters and suffixed on collision.
  `export_file` merges readable VEVENT/VTODO components, deduplicates VTIMEZONE by TZID,
  and writes through the store's temp-file plus hard-link path. Existing destinations and
  destinations inside the collection are refused. `app-calendar` now exposes
  `ImportReport`, `ExportReport`, `TransferError`, `import_file` and `export_file`;
  `store::atomic_create` is crate-visible. D-0024 records the policy.
- 2026-11-26 agent: `app-ui` gained "Import ICS" and "Export ICS" command palette entries
  and calendar keys `i`/`e`. Both open a one-line path prompt; import creates the calendar
  folder, reloads the view and shows `Imported N items` (plus skipped/warning counts),
  export shows `Exported N items to <path>`, and failures stay under the prompt. The
  calendar header has a separate notice line so a reload does not clear the result.
- 2026-11-26 agent: tests pass: `cargo test -p app-calendar` 41/41 with eight transfer
  tests covering split/grouping, BOM input, timezone/alarm/X-property preservation,
  duplicate UID skip, name collision, UID-less and malformed input, export merge,
  no-overwrite/inside-folder refusal, and export→import round-trip;
  `cargo test -p app-ui` 59/59 with one new palette/key flow test. Workspace nextest is
  191 passed, 1 skipped. `cargo fmt`, clippy and `./scripts/check.sh` are green.
- 2026-11-26 agent: real UI evidence under a nested X11 server (`Xvfb :99` + openbox)
  because XWayland on this GNOME session ignored XTEST pointer motion and key injection
  (the pointer stayed at 2185,564). With `/tmp/opencode/m4-007-vault` and a two-component
  source, `i` + `/tmp/opencode/m4-007-import.ics` created
  `import-one@example.com.ics` and `import-todo@example.com.ics`, and the month grid showed
  `Imported 2 items from m4-007-import.ics` plus the new 10:00 event
  (`/tmp/opencode/m4-007-imported.png`). `e` + `/tmp/opencode/m4-007-export.ics` wrote one
  VEVENT pair, one VTODO and one VTIMEZONE with notice `Exported 3 items`
  (`/tmp/opencode/m4-007-exported.png`). Re-exporting the same path showed
  `export file already exists` and left the file byte-identical
  (`/tmp/opencode/m4-007-export-refused.png`); ctrl-shift-p listed both commands
  (`/tmp/opencode/m4-007-commands.png`).

## Result

The calendar can now move in and out as a single `.ics`: import splits a multi-component
file into one vdir resource per UID (keeping recurrence exceptions together and timezones
attached), skips UIDs that already exist, and never overwrites a file; export merges all
readable events and VTODOs into one calendar with a single copy of each timezone and
writes it create-new. The command palette and `i`/`e` make both reachable by keyboard with
a typed path, and the calendar reports counts or keeps the error in the prompt.

Follow-ups: CalDAV (the next M4 task), import update/conflict-copy semantics for existing
UIDs, per-resource timezone filtering, iTIP `METHOD` handling, webcal subscriptions,
multiple collections, and a native file picker if typing paths proves slow.
