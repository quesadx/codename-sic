---
id: M11-006
title: Hardening pass over M11
phase: M11
status: doing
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

- [ ] Switching to a vault applies that vault's saved `task_grouping`, and the next save
      writes it back.
- [ ] The project page count includes every non-open task (done and cancelled), labelled
      as closed tasks; the status bar follows.
- [ ] The Calendar Day list carries the pointer-first `shortcut:` comment.
- [ ] `calendar_view`'s module note names the covered range, not one date.
- [ ] Tests cover the vault-switch grouping and the closed count; `./scripts/check.sh`
      passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

## Result
