---
id: M4-007
title: ICS import and export
phase: M4
status: doing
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

- [ ] Importing a multi-event `.ics` writes vdir resources grouped by UID, preserves
      VTIMEZONE, recurrence, alarms and unknown properties, and never overwrites or
      duplicates an existing UID.
- [ ] Import reports UID-less components and malformed sibling resources without losing
      the groups that did import; a malformed input file writes nothing.
- [ ] Export merges all readable events/todos into one calendar with one copy per
      timezone, and refuses an existing file or a path inside the calendar folder.
- [ ] The command palette and calendar keys `i`/`e` import and export by typed path, and
      the calendar shows the result or the error.
- [ ] `./scripts/check.sh` passes.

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

## Result

Pending.
