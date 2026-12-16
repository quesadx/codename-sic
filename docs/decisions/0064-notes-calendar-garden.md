# D-0064: Notes, a plain .ics calendar and the Garden; projects and tasks are cut

- Status: accepted
- Date: 2026-12-16
- Task: M39-001

## Context

The inbox, the Tasks view, project hubs, capture and repository links made the product
hard to read: Home asked "what now?" across five kinds of thing, and most of the code and
tests served the task and project layers rather than writing notes. The user asked for a
logical redesign that keeps notes, the calendar and the Garden, and nothing else.

## Decision

- **Cut:** projects (`app-projects`, `.ksic/projects.json`, hubs, the Projects tab, repo
  marks in the tree), `app-git`, tasks (the index table, the Tasks tab, toggling and due
  dates, tasks in the calendar and on Home), the capture prompt and its grammar, the
  `inbox` and `repos_root` settings, and their palette commands and keys (`ctrl-t`,
  `ctrl-g`, `ctrl-n`, `ctrl-shift-b`).
- **Calendar:** a plain vdir of `.ics` files with the month and week grids, the Day panel,
  the event form, reminders and import/export, as before. Its one extra is a link from an
  event to one note; the picker offers notes only.
- **Home:** today's events and recent notes, and the Garden link.
- **Kept:** the Garden, drawings, math and every note feature. `- [ ]` lines stay plain
  Markdown in the editor.

Old state is read, never rewritten. A saved `tasks` or `project` tab reads as an unknown
view and is dropped on restore. Old `inbox` and `repos_root` keys are ignored without a
warning. An event's older folder link stays in its `.ics`: the form keeps it selectable,
saving keeps it, and opening it says the target is not found. VTODO components already in
a calendar file are still preserved by import, export and delete. The index drops its
`tasks` table in a new migration.

## Consequences

The workspace loses two crates and `git2`/`libgit2`. The rail has four view cells and the
welcome guide has three steps. Bringing tasks back would be a new task with its own
decision, not a revert. Supersedes the project and task parts of D-0045, D-0046 and
D-0052: event links still follow renames.
