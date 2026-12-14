# Release note — 0.1.0-preview

The first public preview. ksic is a local-first desktop workspace for Markdown notes,
tasks, calendar and projects in one vault. It runs on Linux through Nix; see the
README for install steps and the full list of known limits.

## Safe with your files

- Every write goes through a temp file, sync and rename; a crash leaves the old or the
  new file, never half of one. A read-only note or calendar file is refused, not
  replaced.
- Deleted notes, folders and events move to the vault's `.trash/`. Closing, quitting or
  switching away from unsaved changes asks Save / Discard / Cancel.
- A note changed on disk reloads in a clean tab and keeps your buffer in a dirty one.
- Hand-edited `.ksic/projects.json` entries ksic cannot use are kept as written.
- A panic writes `panic.log` beside `ksic.log` in `~/.local/state/ksic/logs`.

## What is in it

- Notes: Live and Source editors, reading view, wikilinks with completion, backlinks,
  link-rewriting renames, find in note, full-text search, daily notes and tabs.
- Tasks: Obsidian Tasks syntax; Today, Upcoming, Overdue, No date and Done; a task's
  day is its due date, else its scheduled date, on every surface; one capture prompt for
  tasks and events.
- Calendar: month and week grids with a Day list; repeat, reminder, location and notes;
  UTC and time-zone events at local time (D-0055); skip one occurrence; ICS import and
  export.
- Projects: registry folders and git repositories, a hub with notes, tasks, linked
  events and read-only git status; nested projects count each task once.

## Not in this preview

Remote sync, exports beyond ICS, an updater, installers other than Nix, repeating
tasks, editing one occurrence of a series, screen-reader access to the editor, editor
splits, a graph view, plugins and mobile.

# Release note — M15 overhaul

- Tasks, Calendar, Projects, Home and Garden are tabs; the sidebar is the Notes tree and
  the rail has five view cells with the sidebar toggle and New note/New folder pinned below.
- **`_project.md` is no longer a project marker.** A folder is a project if it holds a
  `.git` or is in `.ksic/projects.json`. A non-repository folder that was a project only
  through its marker must be re-added once with **Use folder as project**; the note stays
  as an ordinary note and nothing is deleted.
- **`.ksic/` now holds durable files:** `settings.json`, `keymap.json` and `projects.json`
  commit with the vault; only `workspace.json` is disposable. ksic writes
  `.ksic/.gitignore` for it. Vaults without their own settings or keymap still read the
  config-directory files.
- Capture is one prompt for tasks and events, and goes to the note you are in, else the
  vault inbox. ksic no longer creates a per-folder `Inbox.md` or writes inside a repo.
- Keymap action names are unchanged, so existing bindings keep working.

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
- Recurring events show on every occurrence, marked with `↻`; EXDATE days and moved
  instances are honoured. Editing opens the whole series and the editor says so.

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
