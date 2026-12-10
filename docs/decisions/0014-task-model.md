# D-0014: Task model and parsing

- Status: accepted; amended by D-0037 (project/repo/follow-up fields removed)
- Date: 2026-11-25
- Task: M3-001

## Context

Stack §7 defines tasks as Markdown checkbox lines with inline metadata, parsed by
`pulldown-cmark` and `winnow`, and indexed in SQLite. M3-001 needs a read-only task model
that keeps byte offsets into the original note, reads Obsidian Tasks-style emoji metadata,
and feeds a rebuildable index. The index must stay disposable; note bytes remain the
source of truth.

## Decision

Add to `app-core`:

- `winnow` `1` (resolved `1.0.5`) with
  `default-features = false, features = ["ascii", "parser", "std"]`.
  Parsers are small functions over `&str`; combinators are used where they clarify the
  grammar, and literal checks handle the fixed emoji prefixes.
- `jiff` `1` (resolved `1.0.3`) for civil dates (`jiff::civil::Date`), as the stack names
  it for time outside `app-calendar`.

`task::parse` scans the body line by line. Candidate checkboxes come from pulldown-cmark's
GFM task-list markers, so nested items count while indented code and lazy paragraph
continuations do not; `[-]` is accepted separately inside a list. It recognizes `-`, `*`,
`+` and ordered (`1.`, `1)`) list markers followed by `[ ]`, `[x]`/`[X]` or `[-]`. Code
fences and code spans reported by `markdown::parse` are skipped, so fenced examples are
never tasks. A UTF-8 BOM is skipped like the frontmatter splitter does.
`task::parse_at` shifts offsets for callers that parsed a body slice.

Supported inline metadata, read only at the end of the title in any order:

- Obsidian Tasks dates: `📅 YYYY-MM-DD` (due) and `⏳ YYYY-MM-DD` (scheduled).
- Obsidian Tasks priorities: `🔺` highest, `⏫` high, `🔼` medium, `🔽` low, `⏬` lowest.
- Project fields: `project: <value>`, `repo: <value>`, `follow-up: <value>`.

Each value keeps its source range. Values are single tokens: a space ends the field, so
`project: My Project` stays in the title. Unknown, malformed or mid-title metadata stays in
the title; a bad date does not discard the task. A title must contain a non-empty value, so
a bare `- [ ] 📅 2026-11-25` is not a task.

The index gains one migration: a `tasks` table keyed by `(note_id, ordinal)` with status,
title, task and title ranges, and nullable metadata values. `rebuild`, `sync_paths` and
`rescan` derive rows from the same parse; deleting a note cascades its tasks. `Index::tasks`
filters by status, project, repo and `due <= date` (ISO strings compare chronologically).

## Consequences

Files stay the only source of truth; the task table is rebuilt like the rest of the index.
Tasks are recognized one per line: multi-line items contribute only their first line, and
nested items are independent tasks. Recurrence, done/cancelled dates, created dates,
dependencies, Dataview `[field:: value]` metadata and checkbox editing are deliberately out
of scope. Upgrade when the task UI or VTODO mapping needs those fields; extend
`TaskMetadata` and the table in one migration rather than re-parsing at read time.
