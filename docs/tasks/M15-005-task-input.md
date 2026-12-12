---
id: M15-005
title: Task input, date picker and capture routing
phase: M15
status: doing
depends_on: [M15-002, M15-004]
branch: task/M15-005-task-input
---

## Goal

Hand-typed and captured dates work, capture previews what it parsed, the date picker is
one reusable component, and capture routes to the active note, then the inbox. D-0047 and
D-0048 must be accepted before this starts.

## Context

- Read `due:YYYY-MM-DD` and `[due:: YYYY-MM-DD]`; the app never writes them and
  normalises to 📅 on edit.
- Natural date grammar, `!high`/`!med`/`!low`, the trailing-token rule and the `\` escape
  are D-0047's. Times and ranges are parsed here but only M15-010 uses them to make
  events; in this task a time token is left in the title.
- Routing (D-0048): the active note tab; else the inbox from M15-002. The hub's
  `Tasks.md` joins in M15-007. A note inside a repo routes to the inbox and the prompt
  says so.
- The picker is the shared date input, also used by M15-006 and M15-010.

## Scope

In: `due:` read support, the capture parser and live preview, the date picker component,
the priority mark, capture routing, stopping per-folder `Inbox.md` creation, proptests.

Out: events from the prompt (M15-010), hub `Tasks.md`, recurrence, `@note` targets,
"Move to…".

## Acceptance criteria

- [ ] `due:2026-12-14` and `[due:: 2026-12-14]` show as due dates; saving never rewrites
      them except to normalise to 📅 on a date edit.
- [ ] `Call mom fri !high` writes `- [ ] Call mom ⏫ 📅 <date>` (the parser reads
      either order); `Fri night party` and `Read ch.4` stay titles; `\` escapes the parse.
- [ ] The prompt shows the parsed date and priority before Enter and the target as
      `Add to <note>`.
- [ ] The picker offers Today / Tomorrow / Next week / pick and clear, and replaces the
      typed-text `d` flow (key kept).
- [ ] Capture in a note appends to that note, saving a dirty buffer first and refusing
      with the error shown if that fails; on a view tab it appends to the inbox; inside a
      repo it appends to the inbox and says so.
- [ ] No new per-folder `Inbox.md` is created; existing ones stay ordinary notes and their
      tasks still count.
- [ ] Proptests for the date/priority parser; test: capture in a note appends to that note.
- [ ] X11 screenshots of the prompt preview and the picker recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
