---
id: M11-005
title: Claims copy and the event editor's series line
phase: M11
status: todo
depends_on: [M11-002, M11-003]
branch:
---

## Goal

Make the docs claim only what the code does, and tell the event editor when it is
editing a series. PRODUCT drops recurring events, the agenda view and legacy projects;
DESIGN states the surface rule, the five-pane rail, the Tasks grouping, the Day list and
the removed pinned New event; the release note describes the grouping, tree marker and
project page.

## Context

- The plan is [plans/markdown-first.md](../plans/markdown-first.md), step 5, and the
  claims rule.
- Recurrence stays marked, not expanded: the editor says only the stored occurrence is
  shown; edits apply to the whole series.
- Per AGENTS.md, a doc-only task runs `/graphify . --update` before writing its Result.

## Scope

In: `docs/PRODUCT.md`, `docs/DESIGN.md`, `docs/RELEASE.md`,
`app-ui/src/shell/{calendar,mod,tests}.rs`, this task file.

Out: recurrence expansion, event categories, per-vault theme.

## Acceptance criteria

- [ ] PRODUCT no longer claims recurring events, an agenda view or legacy projects; it
      names Tasks by project / By due and the Calendar Day list.
- [ ] DESIGN states the surface rule, the five-pane rail, the grouping header, the Day
      list order and the removal of the pinned New event and Agenda.
- [ ] RELEASE describes the task grouping, the tree marker and the project work surface.
- [ ] The event editor shows `Series · only the stored occurrence is shown` for a
      recurring event and nothing for a one-off.
- [ ] The app-ui test covers the series line; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
/graphify . --update
```

## Log

## Result
