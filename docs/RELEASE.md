# Release note — 0.1.2-preview

- Large notes are much quicker: a 1 MB note scrolls and repaints about 4x faster (frame
  31 -> 7.7 ms), opens faster, and typing in it costs a quarter less (47 -> 35 ms a key).
  A 20 KB note's frame drops from 1.5 to 0.9 ms.
- Less memory: a large note uses about 65% less (1 MB note: 118 -> 41 bytes per source
  byte), open tabs no longer keep a second copy of their text, and the GPU holds about
  4 MB less.
- No change to your files or settings.

## Install

- **Nix:** `nix run github:quesadx/ksic`, or `nix run github:quesadx/ksic#gl` off NixOS.
- **No Nix:** download `ksic-x86_64.flatpak` below, then
  `flatpak install --user ./ksic-x86_64.flatpak`.

Still a raw preview: back up your vault. Not included: sync, an updater.

# Release note — 0.1.1-preview

- Fast PDF viewer: pages stream in and hidden tabs release their caches.
- Split view, tab drag between panes and torn-off windows; smoother tab drops.
- The rail's Notes cell follows the front tab, not the sidebar.
- Fix: concurrent first opens of a vault no longer race the index's WAL switch.

## Install

- **Nix:** `nix run github:quesadx/ksic`, or `nix run github:quesadx/ksic#gl` off NixOS.
- **No Nix:** download `ksic-x86_64.flatpak` below, then
  `flatpak install --user ./ksic-x86_64.flatpak`.

Still a raw preview: back up your vault. Not included: sync, an updater.

# Release note — 0.1.0-preview

First public preview of ksic: Markdown notes, a plain `.ics` calendar, drawings and the
Garden. Linux only, no account, no telemetry.

## Install

- **Nix:** `nix run github:quesadx/ksic`, or `nix run github:quesadx/ksic#gl` off NixOS.
- **No Nix:** download `ksic-x86_64.flatpak` below, then
  `flatpak install --user ./ksic-x86_64.flatpak`.

## What is in it

Notes with wikilinks and live math, drawings saved as plain `.svg`, a calendar, the Garden.

Raw preview: back up your vault. Not included: sync, an updater, tasks and projects.

# Release note — M15 overhaul

- Tasks, Calendar, Projects, Home and Garden are tabs; the sidebar is the Notes tree and
  the rail has six view cells with the sidebar toggle and New note/New folder pinned below.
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
