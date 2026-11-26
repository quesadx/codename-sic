---
id: M5-001
title: Project model and index
phase: M5
status: done
depends_on: []
branch: task/M5-001-project-model
---

## Goal

Make a project a first-class vault object: a note whose frontmatter marks it as a
project is parsed into a typed `Project` (status, owners, milestones, linked repos) and
can be listed without scanning every note body. No UI yet; this is the model and lookup
M5-002…M5-005 build on.

## Context

- Stack §7: project = Markdown note with frontmatter (status, milestones, linked repos,
  owners); tasks carry `project:` metadata already parsed by `app-core::task`.
- Stack §13: `app-projects` owns the project model and view data, uses `jiff`.
- D-0014 (task metadata), D-0015 (task index rows), M3-001/M3-002.
- `app-core::frontmatter` already keeps unknown keys in `Frontmatter::extra`; the index
  stores every frontmatter key as JSON in the `frontmatter` table.

## Scope

In:

- New workspace crate `app-projects` depending on `app-core` and `jiff`.
- `Project::from_note(text) -> Result<Option<Project>, ProjectError>`: `None` when the
  frontmatter is absent or its `type` is not `project` (case-insensitive); otherwise:
  - `title`: frontmatter `title`, else the first heading, else the file stem (reuse the
    note/index fallback rule).
  - `status`: trimmed, lowercased frontmatter `status`; missing means `active`. Any
    value is accepted; `active`, `paused` and `done` are the documented ones.
  - `owners`: string or list of strings.
  - `repos`: string or list of strings, kept verbatim (paths or URLs; M5-003 resolves).
  - `milestones`: list of either a bare name string or a mapping with `name`
    (required), `due` (ISO date, `jiff::civil::Date`) and `done` (bool, default false).
    A malformed entry is an error naming the milestone; the rest of the project is not
    silently dropped.
  - Unknown keys are ignored.
- `app-projects` helpers to load projects from a vault: given the vault root/list of
  candidate paths, read each project note and return `ProjectRecord { path, project }`,
  sorted by path. A note with invalid frontmatter or a bad milestone is reported per
  file and does not hide the other projects.
- `app-core::Index`: a query for notes whose frontmatter key has a given scalar string
  value (used with `type` = `project`), returning note paths. No project-specific schema
  in `app-core`; the files stay the source of truth.
- Tests: detection and case, defaults, scalar-or-list owners/repos, milestone string and
  mapping forms, bad dates and missing names, title fallbacks, candidate lookup from an
  indexed fixture vault, and a file with bad frontmatter not hiding the others.
- D-0027 records the frontmatter schema, detection rule and the no-project-table choice.

Out:

- Project UI, kanban/timeline, repo resolution or git calls.
- Writing project frontmatter, creating projects from the app, or a project template.
- Task linkage beyond the existing `project:` metadata (the UI filter comes in M5-002).
- A dedicated SQLite project table; project data stays in the note.

## Acceptance criteria

- [x] A note with `type: project` and all fields parses into the typed model; a note
      without it (or with another type) is not a project.
- [x] Missing optional fields take the documented defaults; scalar and list forms of
      `owners` and `repos` agree.
- [x] Milestone strings and mappings parse; a bad date or missing name is an error that
      names the offending entry.
- [x] An indexed fixture vault lists its project notes; one invalid project note does not
      hide the valid ones.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-projects
nix develop -c cargo test -p app-core
nix develop -c ./scripts/check.sh
```

Record the fixture frontmatter, the parsed values and the invalid-entry errors in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M5 order as the first project task; branch
  `task/M5-001-project-model`.
- 2026-11-25 agent: added `app-projects`. `parse` reads a note through
  `app-core::note`, detects trimmed case-insensitive `type: project`, and builds
  title/status/owners/repos/milestones with per-entry milestone errors. `load` uses the
  new generic `Index::notes_with_frontmatter("type", "project")` query and reports vault
  or parse failures per file. D-0027 records the schema and the no-project-table choice.
- 2026-11-25 agent: `cargo test -p app-projects` 7/7 plus 2 proptests (full fixture,
  defaults and title fallbacks, scalar/list agreement, malformed milestones naming the
  entry, field types, loader isolation, arbitrary text, detection); `cargo test -p
  app-core` 51/51 with the new frontmatter query test (case-insensitive scalar match,
  lists excluded, absent value). Clippy `-D warnings` clean.
- 2026-11-25 agent: `./scripts/check.sh` passes: fmt, clippy, 217 nextest tests (1
  skipped), doctests, machete, deny, audit and the dependency policy. The first run
  caught a wildcard path dependency in `app-projects`; it now carries `version =
  "0.0.0"` like the other workspace crates.

## Result

`app-projects` is the M5 project boundary. A note with `type: project` (trimmed, ASCII
case-insensitive) parses into title, status, owners, repos and milestones from its own
frontmatter; title falls back through heading and file stem, status defaults to
`active`, owners/repos accept scalar or list forms, and milestones accept names or
name/due/done mappings. Bad entries error with their 1-based position while the loader
reports the file and keeps the other projects. Listing uses the generic
`Index::notes_with_frontmatter` query and re-reads only project notes, so the index
remains disposable and files stay the source of truth. D-0027 records the schema.

Follow-ups: M5-002 consumes `ProjectList` for the Projects pane; M5-003 resolves the
verbatim `repos` entries. No project table was added; revisit if project counts make the
per-file reads visible.
