---
id: M11-005
title: Claims copy and the event editor's series line
phase: M11
status: done
depends_on: [M11-002, M11-003]
branch: task/M11-005-claims-copy
---

## Goal

Make the docs claim only what the code does, and tell the event editor when it is
editing a series. PRODUCT drops recurring events, the agenda view and legacy projects;
DESIGN states the surface rule, the five-pane rail, the Tasks grouping, the Day list and
the removed pinned New event; the release note describes the grouping, tree marker and
project page.

## Context

- The plan is [plans/markdown-first.md](../archive/plans/markdown-first.md), step 5, and the
  claims rule.
- Recurrence stays marked, not expanded: the editor says only the stored occurrence is
  shown; edits apply to the whole series.
- Per AGENTS.md, a doc-only task runs `/graphify . --update` before writing its Result.

## Scope

In: `docs/PRODUCT.md`, `docs/DESIGN.md`, `docs/RELEASE.md`,
`app-ui/src/shell/{calendar,mod,tests}.rs`, this task file.

Out: recurrence expansion, event categories, per-vault theme.

## Acceptance criteria

- [x] PRODUCT no longer claims recurring events, an agenda view or legacy projects; it
      names Tasks by project / By due and the Calendar Day list.
- [x] DESIGN states the surface rule, the five-pane rail, the grouping header, the Day
      list order and the removal of the pinned New event and Agenda.
- [x] RELEASE describes the task grouping, the tree marker and the project work surface.
- [x] The event editor shows `Series · only the stored occurrence is shown` for a
      recurring event and nothing for a one-off.
- [x] The app-ui test covers the series line; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
/graphify . --update
```

## Log

- 2026-12-10 agent: branch `task/M11-005-claims-copy`. `CalendarEditor` carries the
  edited event's `recurring` flag; `new_calendar_editor` takes an `EventFields` draft and
  the form shows the muted `Series · only the stored occurrence is shown` line only for a
  series.
- 2026-12-10 agent: PRODUCT drops the agenda view, recurring events and legacy projects;
  it names Tasks by project / By due and the Calendar Day list. DESIGN gains the surface
  rule, the five-pane rail, the grouping header, the Day list order and marker, the month
  dot, the project work surface and the series line; the Agenda and pinned New event
  wording is gone. RELEASE is rewritten for this release.
- 2026-12-10 agent: tests: a one-off editor has no series line; the recurring Weekly
  fixture shows it. app-ui has 227 tests.
- 2026-12-10 agent: `graphify . --update --code-only` refreshed the code graph; semantic
  doc extraction needs an API key on this machine.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. The docs now claim only what the code does: one Tasks pane with two groupings, a
Calendar Day list shared with due tasks, marked-but-not-expanded recurrence, one folder
project identity and a project work surface. The event editor tells the truth about a
series, and the release note describes the task grouping, tree marker and project page.
Verification: 227 app-ui tests and the full check pass.
