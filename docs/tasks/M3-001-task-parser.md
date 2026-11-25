---
id: M3-001
title: Markdown task parser and index
phase: M3
status: doing
depends_on: [M2-008]
branch: task/M3-001-task-parser
---

## Goal

Turn Markdown checkbox lines into an indexed task model with stable source offsets, so a
vault can be queried for its tasks without parsing files at read time. Parsing is read-only;
the SQLite index remains disposable.

## Context

- Stack §7 (Obsidian-style checkbox syntax, `pulldown-cmark` + `winnow`) and §5 (index).
- M2-008 closed M2 and identified this parser/index work as the next planning step.
- `app-core::markdown` already excludes code and link ranges; `app-core::index` owns the
  rebuildable index. Reuse both rather than adding another parser or database path.

## Scope

In:

- Add `app-core::task`: a `Task` model with source byte ranges, completion state, title and
  supported inline metadata: due, scheduled, priority, project, repo and follow-up.
- Recognize real Markdown list-item checkboxes (`-`, `*`, `+` and ordered markers), nested
  items and Obsidian Tasks-style metadata. Preserve source ranges that slice the original
  note; do not reinterpret fenced/indented code, inline code or metadata-looking text in
  link destinations as tasks.
- Read ISO due/scheduled dates with `jiff`; keep task recurrence and advanced Tasks-plugin
  fields out of scope.
- Index tasks in a new migration: note path, completion, title, supported metadata and
  source ranges. Rebuild and incremental note updates remove/replace tasks for that note;
  queries return tasks filtered by completion, project, repo and date.
- Fixtures plus proptest: no panic, deterministic output and valid in-source byte ranges.

Out:

- Task UI, quick capture, editing/round-trip formatting, VTODO mapping and agenda views.
- Recurrence, reminders, arbitrary metadata round-tripping and standalone tasks.
- Changing Markdown rendering or existing note search behavior.

## Acceptance criteria

- [ ] Checkbox tasks in the fixture corpus parse with correct state, title, metadata and
      source ranges; code and non-checkbox list items produce no tasks.
- [ ] Rebuilding the index twice yields identical task rows; deleting and rebuilding the
      database loses no task information.
- [ ] Incremental updates replace only the edited note's tasks, and deleted notes lose
      their tasks.
- [ ] Filtered queries agree with parser output.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core task
nix develop -c cargo test -p app-core index
nix develop -c ./scripts/check.sh
```

Record fixture coverage, query results, proptest counts and any deliberate syntax limits
in the log.

## Log

- 2026-11-25 agent: cut at the M2/M3 boundary from the next step recorded by M2-008;
  started on branch `task/M3-001-task-parser`.

## Result

Pending.
