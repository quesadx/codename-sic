---
id: M30-001
title: Clean-vault walk
phase: M30
status: done
depends_on: [M30-006]
branch: "task/M30-001-clean-vault-walk"
---

## Goal

A fresh empty vault and a copy of a real one survive the first-week path without a dead end.

## Context

Preview plan ([plans/preview.md](../archive/plans/preview.md)), Step 2.

## Scope

In: first run, new note/folder, task capture, event capture, project add, search, rename with links, delete and undo, quit with a dirty tab, in an empty vault and a copy of a real one. File every failure as a task; fix only blockers. Out: new features.

## Acceptance criteria

- [x] The walk is recorded in the Result (or the Xephyr skip, per AGENTS.md).
- [x] Every failure is fixed (blocker) or filed as a task.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: Xephyr walk on `main` after M29-006/M28-002 (debug build, private
  config/state/data and `HOME` in a scratch directory). First run showed the setup
  window; typing a name and Enter created `~/Walk` and reached Home ("Nothing due
  today", New note). Capture `Essay draft by fri !high` wrote
  `- [ ] Essay draft ⏫ 📅 2026-12-18` to the new `Inbox.md`; capture
  `Party sat 22:00-01:00` wrote an event with DTEND on the next day. New note `Plan`
  saved with a `[[Ideas]]` link. Palette Rename note `Plan` to `Roadmap` rewrote
  `[[Plan]]` in Inbox. New project `Thesis` created `Projects/Thesis`, registered it and
  opened its hub (Reveal shown). Move note to trash put `Roadmap.md` in `.trash/`. A
  dirty Inbox plus `ctrl-q` asked "Quit ksic?" with Discard / Cancel / Save; Save wrote
  the file and exited. The log had only Xephyr environment lines (no pointer device,
  no D-Bus service).
- 2026-12-14: the odd-vault walk (copy of a large, messy vault) is in M30-003.
- 2026-12-14: no blockers. Filed M30-007: the palette finds "Move note to trash" by
  "trash" but not by "delete".

## Result

Done. A new user goes from the setup window to Home and through notes, tasks, events,
projects, rename, trash and quit without a dead end or data loss. Follow-up: M30-007.
