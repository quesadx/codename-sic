---
id: M11-008
title: Calendar event categories and link picker
phase: M11
status: doing
depends_on: []
branch: task/M11-008-calendar-polish
---

## Goal

The calendar event form reads and writes iCalendar `CATEGORIES`, lets the user create
categories, and the calendar filters by them. The Link field becomes a grouped, searchable
combo instead of a typed path: projects first, then open notes, then the rest of the
vault.

## Context

- `docs/plans/markdown-first.md` deferred event categories until a filter or visible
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

- [ ] `CalendarEvent` and `EventFields` carry categories. Create writes one `CATEGORIES`
      entry with comma-separated text values; update replaces only that property; clearing
      removes it. A foreign `X-` property, recurrence and alarms survive.
- [ ] The event form has a Categories field: comma-separated, trimmed, empty values
      dropped, repeated values deduplicated. Editing pre-fills the stored categories and
      saving without the field clears them.
- [ ] The calendar header offers a category filter when loaded events have categories.
      It filters the month cells, week columns and Day list; All clears it. Reloading
      after the selected category disappears clears the filter instead of hiding
      everything.
- [ ] A Day list row shows its categories as muted text; the month and week grids stay
      one line per event.
- [ ] The Link field is a grouped searchable select: Projects, Open notes (active tab
      first), All notes, Other folders. The stored link is preselected, including a stale
      path that no longer exists. Clearing the selection removes the link on save.
- [ ] Tests cover the ICS round-trip/clear/preserve, the form save, the filter, the group
      order and the stale-link choice. `cargo test -p app-calendar`,
      `cargo test -p app-ui --lib` and `./scripts/check.sh` pass.
- [ ] X11 evidence records the categories field, the filter and the grouped Link select.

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

## Result
