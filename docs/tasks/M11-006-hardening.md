---
id: M11-006
title: Hardening pass over M11
phase: M11
status: done
depends_on: [M11-005]
branch: task/M11-006-hardening
---

## Goal

Close the small correctness and polish gaps found in the M11 review: a vault switch must
load that vault's task grouping, the project page counts every closed task rather than
only done ones, and the Day list and calendar view carry the documented pointer-first
limit and an accurate module note.

## Context

- `open_vault` restores tabs and folded folders from the new vault's workspace but kept
  the previous vault's `task_grouping`.
- The plan says closed tasks appear only in the project page count; cancelled tasks are
  closed too.
- The plan asks for the Day list's pointer-first limit to be marked with a `shortcut:`
  comment.

## Scope

In: `app-ui/src/shell/{vault,projects,status_bar,sidebar,tests}.rs`,
`app-ui/src/calendar_view.rs`, `docs/DESIGN.md`, this task file.

Out: new features, recurrence expansion, rail consolidation.

## Acceptance criteria

- [x] Switching to a vault applies that vault's saved `task_grouping`, and the next save
      writes it back.
- [x] The project page count includes every non-open task (done and cancelled), labelled
      as closed tasks; the status bar follows.
- [x] The Calendar Day list carries the pointer-first `shortcut:` comment.
- [x] `calendar_view`'s module note names the covered range, not one date.
- [x] Tests cover the vault-switch grouping and the closed count; `./scripts/check.sh`
      passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M11-006-hardening`. A vault switch now applies the new
  vault's `task_grouping`; the existing switch test sets the first vault to By due and
  proves the second reads By project from its own workspace.
- 2026-12-10 agent: the page count is `project_closed_count`, covering done and
  cancelled tasks, labelled "closed tasks"; the status bar follows. The project fixture
  gained a cancelled task and the page tests expect two closed tasks before a toggle and
  three after.
- 2026-12-10 agent: added the pointer-first `shortcut:` comment to the Day list and
  corrected the calendar view module note.
- 2026-12-10 agent: `./scripts/check.sh` green before the UI run.
- 2026-12-10 agent: X11 evidence on `:0` (`env -u WAYLAND_DISPLAY`) with
  `/tmp/opencode/sic-m11-vault` and `/tmp/opencode/m11-repo`; screenshots in
  `/tmp/opencode/`:
  `m11-notes.png` (five rail cells, muted project marker after Sic);
  `m11-tasks-project.png` (By project: `Sic · 3 open`, closed rows muted, `No project ·
  1 open` last); `m11-tasks-due.png` (By due: Today and Tomorrow only);
  `m11-project-page.png` (Sic page: repository main · clean, latest commit, `../m11-repo`
  Open, three open task rows, `2 closed tasks`, New note/New task, no notes list, Sic view
  tab beside Inbox.md); `m11-calendar-day.png` (Day list: three due tasks, all-day
  Offsite, 09:00 Standup; header `3 open tasks · 2 events`; accent squares on 10 and 11;
  `↳ Offsite` on 11); `m11-calendar-next.png` (tomorrow: one due task, full `Offsite`
  title, continuation pill and dot); `m11-lens-notes.png` (Notes rail cell selected while
  the Calendar tab stays open and rendered).
- 2026-12-10 agent: final `./scripts/check.sh` green.

## Result

Done. The M11 review gaps are closed: per-vault task grouping, a truthful closed-task
count (done and cancelled, not just done), the documented Day list pointer-first limit and
an accurate calendar view note. Verification: the affected app-ui tests and the full
check pass.
