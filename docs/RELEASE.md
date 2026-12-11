# Release note — one task pane, a shared date axis and project folders

This release simplifies the task and date surfaces: Tasks is one pane, the Calendar Day
list pairs events with the work due that day, and the project page is the folder's work
surface instead of a second copy of the tree.

## Tasks

- One Tasks pane with a **By project** / **By due** header. By project is the inventory:
  every task grouped by its project folder, closed rows muted. By due is the plan: open
  tasks in Overdue / Today / Tomorrow / each date / No due date, with closed tasks hidden.
- `ctrl-t` opens Tasks and `ctrl-g` toggles the grouping without opening the calendar.
  The last grouping is saved in `.ksic/workspace.json`; a missing or older file reads as
  By project.
- `d` sets a task's due date and `shift-d` clears it. Only the `📅` token and its
  surrounding space change; the rest of the line stays byte-identical.
- The status bar counts open tasks.

## Calendar

- The sidebar's Calendar pane is the **Day list**: open tasks due that day, then all-day
  events, then timed events by time. A task marker toggles in place; the row opens its
  source note. The duplicate pinned New event is gone; the calendar header keeps one.
- The month grid marks days with open due tasks using the accent square.
- Multi-day events render on every day they cover. All-day `DTEND` stays exclusive, a
  timed end at midnight does not cover the next day, and a duration resolves from the
  start.
- Recurrence is marked with `↻`, not expanded: only the stored occurrence is shown. The
  event editor says so when it edits a series.

## Projects

- A project is still a vault folder containing `_project.md`; the folder name is the
  title and every note under it belongs to the project. The Notes tree now marks project
  folders and offers **Open project** in the folder menu.
- The project page is the work surface: the title opens the project note, New note and
  New task create work, one repository row shows branch, changes and the latest commit
  with an **Open** action, and the open tasks use the same rows and actions as Tasks. A
  muted closed-task count is the only trace of done and cancelled work; there is no notes
  list because the tree is the index.
- Capture goes to the open project's `Inbox.md`, the active note's project inbox, or the
  vault `Inbox.md`.

## Removed

The Agenda pane, the View menu's Agenda item, the duplicated calendar sidebar New event,
and the legacy `type: project` path are removed. A note with `type: project` is an
ordinary note now; its tasks group by folder or No project. There is no migration because
the app has no users.

## Workspace

Open tabs, the active note, folded folders and the task grouping live in
`<vault>/.ksic/workspace.json`, a small diffable file that travels with the vault. A
missing note is skipped and a malformed file falls back to an empty workspace; `.ksic/`
stays out of the tree and index.
