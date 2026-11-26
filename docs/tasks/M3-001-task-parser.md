---
id: M3-001
title: Markdown task parser and index
phase: M3
status: done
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

- [x] Checkbox tasks in the fixture corpus parse with correct state, title, metadata and
      source ranges; code and non-checkbox list items produce no tasks.
- [x] Rebuilding the index twice yields identical task rows; deleting and rebuilding the
      database loses no task information.
- [x] Incremental updates replace only the edited note's tasks, and deleted notes lose
      their tasks.
- [x] Filtered queries agree with parser output.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-25 agent: added `app-core::task` with `winnow =1.0.5` and `jiff =1.0.3`
  (D-0014). `parse` recognizes `-`/`*`/`+` and ordered checkboxes in `[ ]`, `[x]`/`[X]`
  and `[-]` states, skips code fences/spans, and keeps task and title byte ranges.
  Metadata is read only at the end of the title: `📅`/`⏳` ISO dates, the five Obsidian
  priorities, and `project:`/`repo:`/`follow-up:` values. Malformed, unknown or
  mid-title fields stay in the title. `parse_at` shifts body offsets for indexing.
  Unit tests cover nested states, CRLF, code/link exclusions, metadata stripping and
  proptest offset/determinism checks.
- 2026-11-25 agent: index migration 2 adds the `tasks` table (status, title, task and
  title ranges, nullable scheduled/due/priority/project/repo/follow-up) with a cascade
  from `notes`. `rebuild`, `sync_paths` and `rescan` insert tasks through `parse_at`, so
  unchanged hashes skip rewrites and removed notes drop their rows. `Index::tasks`
  filters by status, project, repo and `due_on_or_before`, ordered by path and source
  order. The deterministic dump now includes task rows.
- 2026-11-25 agent: `cargo test -p app-core task` passes 13/13 and
  `cargo test -p app-core index` passes 11/11, including two rebuilds after deleting the
  database, edit/delete task replacement, and status/project/repo/due filters. D-0014
  records the dependencies, syntax and limits.
- 2026-11-25 agent: `nix develop -c ./scripts/check.sh` passes fmt, clippy, nextest,
  doctests, machete, deny, audit, task board and dependency policy. Audit reports the
  existing nine allowed unmaintained-crate warnings and no vulnerabilities.

## Result

`app-core` now parses and indexes Markdown tasks without touching notes. `task::parse`
returns checkbox tasks with state, title, trailing Obsidian-Tasks metadata and byte
ranges; code blocks and code spans are excluded, and malformed metadata falls back into
the title. The index's second migration stores those tasks keyed by note and ordinal;
rebuild, sync and rescan all derive rows through the same parser, and `Index::tasks`
filters by completion, project, repo and due date. Follow-ups: a task view / quick capture
task is the next planning step; recurrence, done dates, dependencies, Dataview metadata
and interactive checkboxes remain out of scope per D-0014.
