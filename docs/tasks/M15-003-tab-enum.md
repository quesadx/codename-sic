---
id: M15-003
title: One Tab enum
phase: M15
status: doing
depends_on: [M15-002]
branch: task/M15-003-tab-enum
---

## Goal

Notes and the existing destinations are one `Tab` enum with singleton rules, replacing
`showing_view`, `project_open` and the lens/destination rule, with no visible change.
D-0045 must be accepted before this starts.

## Context

- This is the riskiest task in M15: the shell's core state (`shell/mod.rs`, about 1.3k
  lines; `tests.rs`, about 10k). It is a behaviour-parity change.
- The Tasks/Calendar/Projects sidebar panes stay until M15-004/006/007 replace them; the
  "sidebar = Notes tree only" rule becomes true from M15-007.
- Tab identity: a view kind is a singleton, a project hub is one tab per project folder,
  a note is one tab per file.
- Until Home lands in M15-009, an empty restore opens today's default.

## Scope

In: the `Tab` enum and its singleton/identity rules, deleting `showing_view` and
`project_open`, the `calendar` special case and the lens rule from code and DESIGN's
text for it, last-open tab restore through `workspace.json`, porting and splitting the
shell tests per view.

Out: new views, rail changes, removing any sidebar pane, visual changes.

## Acceptance criteria

- [ ] Tests are ported and split per view first, and pass against the old model before the
      swap.
- [ ] `showing_view`, `project_open` and the lens rule no longer exist in `app-ui`.
- [ ] Opening an existing view focuses its tab instead of opening a second; a hub is one
      tab per project folder; a note is one tab per file.
- [ ] Last-open tabs and their order restore on restart; with none, the app opens the
      current default.
- [ ] A dirty note tab keeps the Save / Discard / Cancel flows unchanged.
- [ ] Action names keep working; any renamed one is aliased.
- [ ] No visual change; X11 before/after screenshots recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
