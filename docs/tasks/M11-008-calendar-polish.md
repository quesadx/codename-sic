---
id: M11-008
title: Calendar event categories and link picker
phase: M11
status: done
depends_on: []
branch: task/M11-008-calendar-polish
---

## Goal

The calendar event form reads and writes iCalendar `CATEGORIES`, lets the user create
categories, and the calendar filters by them. The Link field becomes a grouped, searchable
combo instead of a typed path: projects first, then open notes, then the rest of the
vault.

## Context

- `docs/archive/plans/markdown-first.md` deferred event categories until a filter or visible
  consumer existed. The user asked for both creation and filtering, so this task lifts
  that deferral.
- `calcard` parses `CATEGORIES` as comma-separated text values and preserves the property
  on unrelated edits (D-0018). VTODO already reads it in `app-calendar/src/todo.rs`.
- The event Link is one vault path in `X-SIC-LINK` (D-0040). The form currently accepts a
  typed path; the new picker lists projects, then the active tab and the other open tabs,
  then all notes and plain folders. A stale stored link stays selectable so a missing
  target remains recoverable.
- `gpui-kit` 0.13 ships `Select` over `SearchableVec<SearchableGroup<_>>`, which gives the
  grouped searchable dropdown without a new dependency.

## Scope

In:

- `app-calendar/src/{lib,event}.rs`: `CalendarEvent.categories`, `EventFields.categories`,
  decode/create/update/clear of `CATEGORIES`; tests.
- `app-ui/src/calendar_view.rs`: categories on `CalendarItem`, derived category list and
  the per-item filter predicate.
- `app-ui/src/shell/{mod,calendar,rows,sidebar,tests}.rs`: form field, header filter,
  Day-list category text, grouped Link select, tests.
- `docs/decisions/0043-event-categories.md`, this task, `docs/PLAN.md` and the M11 plan's
  deferral line.
- `docs/PRODUCT.md` only if the final copy needs the category filter named.

Out:

- Category colors, a category registry/settings, a persisted filter, or category editing
  in imported components beyond the form field.
- Rewriting stale event links on rename; D-0040 stays.
- Recurrence expansion.

## Acceptance criteria

- [x] `CalendarEvent` and `EventFields` carry categories. Create writes one `CATEGORIES`
      entry with comma-separated text values; update replaces only that property; clearing
      removes it. A foreign `X-` property, recurrence and alarms survive.
- [x] The event form has a Categories field: comma-separated, trimmed, empty values
      dropped, repeated values deduplicated. Editing pre-fills the stored categories and
      saving without the field clears them.
- [x] The calendar header offers a category filter when loaded events have categories.
      It filters the month cells, week columns and Day list; All clears it. Reloading
      after the selected category disappears clears the filter instead of hiding
      everything.
- [x] A Day list row shows its categories as muted text; the month and week grids stay
      one line per event.
- [x] The Link field is a grouped searchable select: Projects, Open notes (active tab
      first), All notes, Other folders. The stored link is preselected, including a stale
      path that no longer exists. Clearing the selection removes the link on save.
- [x] Tests cover the ICS round-trip/clear/preserve, the form save, the filter, the group
      order and the stale-link choice. `cargo test -p app-calendar`,
      `cargo test -p app-ui --lib` and `./scripts/check.sh` pass.
- [x] X11 evidence records the categories field, the filter and the grouped Link select.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: cut from the user request; branch
  `task/M11-008-calendar-polish` off `main` (`82e99e2`). The user chose categories read
  from `.ics`, creatable in the form and usable as a filter, plus a link list of projects,
  open notes and all notes.
- 2026-12-10 agent: `CalendarEvent` and `EventFields` carry `categories`; VEVENT decode
  reads every `CATEGORIES` text value and event create/update writes one comma-separated
  entry. Clearing the form removes the property; a foreign property and alarm survive.
  `cargo test -p app-calendar`: 63 passed.
- 2026-12-10 agent: the calendar header gains a `Category:` menu derived from loaded
  events; month cells, week columns, `enter` editing and the Day list share the
  case-insensitive filter, and a reload drops a filter whose category vanished. Day-list
  rows show categories as muted text. The event form takes comma-separated categories,
  trimming and deduplicating them case-insensitively.
- 2026-12-10 agent: the Link field is now a grouped searchable `Select`: `Current link`
  only for a stale stored path, then `Projects`, `Open notes` (active tab first), `All
  notes` and `Folders`. The stored path is preselected; clearing removes it. The form is
  laid out as two rows (Date/Time, Categories/Link) so the footer stays visible at the
  window's 640×480 minimum.
- 2026-12-10 agent: pressing `n` to open the form no longer also types `n` into the
  title; the calendar key handler stops that one key after opening the editor.
- 2026-12-10 agent: `cargo test -p app-ui --lib`: 251 passed; `./scripts/check.sh`
  passed (dependency policy and task board included).
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/m11-008-vault`, config
  `/tmp/opencode/m11-008-config`. The form showed Categories and the `No link` select;
  the filter menu listed `CS101`, `Lab`, `Lecture`; `Lecture` reduced the grid and Day
  list to one event; the Link menu showed Projects, Open notes, All notes and Folders;
  saving the filled form produced `CATEGORIES:Lecture,Study` and
  `X-SIC-LINK:Uni/2026-fall/CS101`. Screenshots:
  `/tmp/opencode/m11-008-shots/22-form.png`,
  `/tmp/opencode/m11-008-shots/23-link-groups.png`,
  `/tmp/opencode/m11-008-shots/05-category-menu.png`,
  `/tmp/opencode/m11-008-shots/06-filter-lecture.png`,
  `/tmp/opencode/m11-008-shots/36-after-save.png`.
- 2026-12-10 agent: docs: D-0043 records the category and picker decisions and amends
  D-0040; `docs/PLAN.md`, `docs/PRODUCT.md`, `docs/DESIGN.md` and the M11 plan's deferral
  now describe the delivered behavior.

## Result

Event categories are standard iCalendar `CATEGORIES`: imported values appear in the
calendar filter and the Day list, and the event form creates, edits or clears them. The
Link field is a grouped searchable select (stale current link, projects, open notes, all
notes, folders) instead of a typed path, with the stored path and missing-target recovery
preserved. `./scripts/check.sh` is green; 251 app-ui and 63 app-calendar tests pass.

Follow-ups: category colors or a registry if a color consumer is designed; chips instead
of comma-separated text if categories outgrow one line.
