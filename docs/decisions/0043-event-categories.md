# D-0043: Event categories and the Link picker

- Status: accepted
- Date: 2026-12-10
- Task: M11-008
- Amends: D-0040

## Context

`docs/archive/plans/markdown-first.md` deferred VEVENT categories until a filter or visible
consumer existed, because a category field with no reader is dead metadata. The user
asked for categories that come from `.ics` files, can be created in the event form, and
can filter the calendar. That is the missing consumer.

D-0040 added one typed vault path to the event form. Typing `Uni/2026-fall/CS101` by hand
is slow and easy to get wrong, while the app already knows the project folders, open tabs
and note paths. The stored path still has to survive when its target disappears.

## Decision

- Event categories are the iCalendar `CATEGORIES` property: free-text values, one entry
  with comma-separated text values. The form takes a comma-separated list, drops empty
  values and case-insensitive duplicates, and replaces every `CATEGORIES` entry on save;
  an empty form field removes the property. Unrelated properties, recurrence and alarms
  stay untouched, following D-0018.
- The calendar header offers a category filter when the loaded events have categories.
  The list is derived from those events, matching is case-insensitive, and the selection
  is session state, not a saved setting. A reload clears a filter whose category no
  longer exists. No color, registry, settings entry or persisted filter is added.
- The Day list shows an event's categories as muted text. The month and week grids stay
  one line per event, so they show the title only.
- The Link field is a grouped, searchable select instead of a text input. Groups are
  `Current link` (only when the stored path is no longer in the vault), `Projects`, `Open
  notes` (active tab first), `All notes`, and `Folders`. Choosing a row stores its vault
  path. A stale stored path stays selectable, so D-0040's recoverable-link rule holds.
- The selected path is still validated by `event_link` before a write. Clearing the
  select clears the link.

## Consequences

Imported `CATEGORIES` become searchable/filterable without a migration; other calendar
clients keep seeing a standard property. The event form no longer creates a link to a
target the picker cannot list, but every vault note and folder is listed, so the typed
form's reach is unchanged. Large vaults rely on the select's search rather than scanning
the full list.

shortcut: categories cannot contain a comma because the form splits on one; upgrade when
a chip editor or category registry is added.
