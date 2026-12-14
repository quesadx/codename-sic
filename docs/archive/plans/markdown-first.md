# Markdown-first vault: content, project folders and one date axis

Status: accepted · 2026-12-10. ADRs
[D-0038](../../decisions/0038-project-page-job.md) and
[D-0039](../../decisions/0039-task-date-surfaces.md) are accepted; tasks
[M11-001](../../tasks/M11-001-surface-rule.md)…[M11-005](../../tasks/M11-005-claims-copy.md)
carry the steps. Supersedes the first draft of this file. Builds on
[tasks-projects.md](tasks-projects.md) and D-0036/D-0037, and lands as phase M11 before
the first release.

Scope: the content/config boundary, the project, task and date surfaces. Theme, event
categories and recurrence expansion are explicitly deferred (see Deferred).

## Decisions locked in review

1. **Editor-first, calendar aside.** Notes are the work. Notes, Tasks, Projects and
   Links are lenses: selecting them never replaces the open note. The Calendar rail cell
   is a destination: it opens the calendar tab and leaves the note open in its tab.
2. **One project identity.** A project is a vault folder with `_project.md`. There is no
   legacy `type: project` path: the app has no users, so the parser, types and capture
   fallback are deleted outright. No migration, no release note.
3. **One job for the project page.** It is a work surface: repository, open tasks and
   the actions that add work. The notes tree is the index; the page does not repeat it.
4. **One task pane, one shared day.** Tasks has two groupings: By project
   (inventory) and By due (plan). The Calendar Day list shows events and open due tasks;
   the month grid marks due days. Grouping and pane selection never change the content.
5. **Only what the code does.** Multi-day events render every day they cover.
   Recurrence is marked but not expanded, so the product stops claiming recurring
   events.

## Core idea

**The vault is the app.** Every durable piece of user content is a Markdown file the
user can read, edit, move and copy without sic. If a feature needs to remember
something, that something lives in a note or is derivable from the notes. There is no
second content store.

Three deliberate exceptions, none of them content:

1. **Calendar events stay vdir `.ics`** (D-0018, D-0020). Calendar interop is the point;
   `.md` events would be a different product. No migration.
2. **Attachments stay binary** (images, PDFs). They are referenced from Markdown.
3. **Preferences and layout stay JSON**, outside the content model: `settings.json`,
   `keymap.json`, `.sic/workspace.json`. These are app state, not notes, and must not
   appear in search or the index.

SQLite remains a disposable cache under the OS data directory, never a source of truth
and never inside the vault.

Practical test for every new feature: *if the user deletes every `.sic/` file and the
index, does the content still work from the `.md` files alone?* Layout and appearance
may reset; notes, tasks and project membership may not. If content breaks, the feature
is storing it in the wrong place.

## The twist

> A Markdown vault with folder projects that group their notes and tasks and can point
> at a git repository outside the vault, plus a calendar whose Day list shares one date
> axis with those tasks. Local files, no account, no webview, no database lock-in.

Each part is ordinary on its own. sic's claim is that a developer's notes, tasks,
repositories and days line up in one place without moving code into the vault or notes
into a database. The calendar is the one non-Markdown format the app itself authors, and
even it stays a file you can copy.

## What stays and what changes

| Thing | Today | Target |
|---|---|---|
| Notes, tasks | `.md` in the vault | unchanged |
| Projects | folder + `_project.md`, plus legacy `type: project` notes | one identity only, still files |
| Project page | repeats the tree's notes and the Tasks pane's tasks | work surface: repo, open tasks, actions |
| Tasks | one pane by project, plus a separate Agenda pane by due | one pane with By project / By due; no Agenda pane |
| Calendar day | selected day's events only | Day list: events and open due tasks |
| Multi-day events | shown on the start date only | shown on every covered day |
| Recurrence | marked `↻`, not expanded, but claimed in PRODUCT | marked, explicitly not expanded, claim removed |
| Event categories | VTODO only; events ignore them | M11-008: created, read and filtered |
| Theme | global `settings.json` | unchanged; per-vault theme deferred |

## Surface rule

The left side navigates and filters; the right side shows content. Selecting a list lens
(Notes, Tasks, Projects, Links) may load data and move focus, but it never changes the
content surface. The Calendar rail cell is the one destination: it opens the calendar
tab, and the note stays open in its tab. Content otherwise changes only from an explicit
open action: a note, a project, or a palette result. Closing the calendar or project
surface is explicit too: its close control, its tab close, or `ctrl-shift-c` for the
calendar.

This is binding for `app-ui` and belongs in `docs/DESIGN.md` when the changes land. Every
lens goes through `show_notes`, `show_task_pane`, `show_projects` or `show_links`; none
may set `showing_view` to false or clear `calendar`/`project_open`. When a dashboard is
open, selecting Notes focuses the Notes tree, not the hidden editor, and Escape from a
lens returns to the Notes pane without closing the dashboard. `toggle_calendar` closes
through `close_calendar`. The acceptance test asserts the view tab stays selected and
`is_dashboard_open()` stays true after each lens, not merely that the note tab index is
unchanged. This removes the current surprise where selecting Agenda opens the calendar
and hides the note, and prevents a future grouping or sub-view from doing the same.

## Claims rule

`docs/PRODUCT.md` and release notes name only behaviour the code has. Until recurrence
expansion exists, say "only the stored occurrence is shown", not "recurring events".
Replace "agenda view" with "Tasks by due", and do not promise legacy `type: project`
notes; that path is deleted. `docs/DESIGN.md` drops the six-pane/Agenda wording, the
calendar sidebar's pinned New event and the "Agenda opens the calendar" sentence when the
changes land.

## Projects

### Why it feels confusing today

- A project is a folder containing `_project.md`; the folder is the identity and every
  note under it belongs to the project.
- Legacy `type: project` notes still open as read-only single-note projects.
- The Projects pane opens a page that duplicates the tree: notes and tasks are listed
  twice, once in the page and once in the sidebar.
- Project metadata is split: the folder name is the title, `_project.md` holds an
  optional `repo:`, and nothing else is editable.
- There is no obvious action that says "this is what a project is for".

The model is sound and file-based. The confusion is **two project identities** (folder
vs legacy note) and **two places to see the same work** (page vs tree), with no stated
job for the page.

### Corrected model

1. **One identity: a folder with `_project.md`.** The folder name is the title, the
   marker body is free prose, and `repo:` is the only reserved key.
2. **The Projects pane is an index, not a mode.** It lists marker folders with open-task
   counts, note counts and New project. Opening a project is an explicit action; merely
   selecting the pane does nothing to the content. Marker folders carry a small muted
   marker in the Notes tree, and offer **Open project** in the tree context menu.
3. **The page is the project's work surface.** Header: back, title (opens
   `_project.md`), folder path, New note, New task, close. Then the repository row, the
   project's open tasks in `sort_tasks` order, and a muted done count. Closed tasks are
   not rows; they appear only in the count. Task rows keep the Tasks actions (space
   toggles, `d` sets due, Enter opens the source note) and share `task_selected`, clamped
   to the project's open tasks. The notes list is deleted; the tree is the index.
4. **Project membership stays path-based.** Moving a note changes its project. No
   `project:` tokens and no JSON membership list.

### Legacy code removal

The app has no users, so there is nothing to migrate. Delete the legacy path outright:
`Project`, `ProjectRecord`, `parse`, `ProjectRef::Legacy`, the legacy capture fallback
and their tests. A note with `type: project` is just a note; its tasks group by folder
or No project like any other note's. No release note.

Capture order is: the open project, then the active note's project folder, else the
vault Inbox.

### Repository link

Keep it cheap and read-only:

- `repo:` in `_project.md`, resolved against the vault root by `app_projects::repo_path`.
- The page shows branch, change counts, ahead/behind and the latest commit, plus the
  declared path. This is the only place a folder's git state appears, so it earns its
  line.
- **Open repository** hands the resolved path to the OS file manager through
  `cx.open_url(file_url(...))`. No new model and no index impact.
- Change/remove stay in the row's context menu. A picked folder must resolve to a git
  repository before anything is written.
- Paths are stored absolute unless they are inside the vault. Hand-written `../code`
  works and survives a vault move; the native picker does not rewrite external siblings
  relative. That limitation is documented rather than solved with path machinery.

Not doing: a read-only external repository node in the explorer (a second content root
in the user's head), editable external files (rejected), a relative picker, or any
project-to-event link. A `project:<folder>` category is an invisible string.

### Resolved open questions

- Does the repo status line earn its place? Yes, one muted line; the page has no other
  git surface.
- Relative or absolute picker paths? Absolute; document `../code`.
- Rename `_project.md` to `Project.md` or `README.md`? No. Renaming breaks every existing
  vault for no functional gain. Label it "Project note" in the UI if needed.
- Does a project need an index note? No. The tree is the index; an index note is stale
  duplication.
- Can the project page show its events? No. A due task already expresses the day the
  project is working toward; events live on the calendar.

## Date surfaces

### Why it feels confusing today

- **Tasks and Agenda are two panes over one list.** Tasks groups by project; Agenda
  groups the same tasks by due date and hides closed ones. The user has to know which
  pane to open, and selecting Agenda also opens the calendar in the content pane, so the
  note they were writing disappears.
- **Calendar** has month and week content and a sidebar list of the selected day's
  events. The calendar's day list has no name of its own, and events never appear beside
  tasks.
- There are two places to read tasks (Tasks, Agenda), and the calendar's day list shows
  only events. Adding tasks there without merging the two task panes would create a
  third place and no single answer to "what is due and what is on today".

### Corrected behaviour

**Tasks** — one pane, two groupings:

- A 26px header offers `By project` / `By due`, the same pattern as Calendar's
  Month/Week. By project is the first-run default; the last grouping persists in
  `.sic/workspace.json` as `task_grouping`, and a missing or older file reads as By
  project.
- **By project** is the inventory: every task grouped by project, as today.
- **By due** is the plan: open tasks grouped Overdue, Today, Tomorrow, each date, then
  No due date. Closed tasks are hidden because a plan is about open work.
- `ctrl-t` opens Tasks; `ctrl-g` toggles the grouping. From another pane it opens Tasks
  in By due; from By due it switches to By project (and back). By due is a list and does
  not open the calendar grid. The `tasks::ToggleAgenda` action ID and `ctrl-g` stay so
  keymaps survive; the label becomes "Tasks by due".
- The View menu drops the Agenda item; Tasks is the one task destination. The palette
  lists "Tasks by due" and both grouping commands, so the header toggle is not the only
  path.
- One task selection, one scroll handle, one empty state, one refresh path and the
  existing combined task+project load. `SidebarPane::Agenda` and `agenda_body` are
  deleted; `agenda_groups` becomes the By due grouping. The rail drops from six panes to
  five.
- The grouping header stays visible in empty and error states. By due's empty state says
  "No open tasks" and offers "Show all tasks" (switches to By project) when the project
  grouping has closed tasks.
- Neither the pane nor the grouping changes the content pane.

**Calendar Day list** (the sidebar body while the Calendar pane is open):

- Shows events and open tasks due that day. Closed tasks stay in By project and are not
  rows here.
- Order: open due tasks, then all-day events, then timed events by time.
- Rows are click-first: the task marker toggles, a task row opens its source note, an
  event opens the editor. The marker click stops propagation so the row still opens the
  note. Arrow keys keep moving the calendar day; keyboard task work stays in Tasks.
  `shortcut: the Day list is pointer-first, add a focus model when it becomes a primary
  task surface.`
- Multi-day events show their full title on every covered day.
- The day header counts open tasks and events; the empty state says "Nothing on this day"
  only when both are empty.
- Loading tasks happens when the calendar opens through `load_tasks`; the day list does
  not need project discovery. `refresh_tasks_if_visible` gains `Calendar` so toggles and
  due edits update the list. Task and event loads are independent: one failure shows a
  muted inline error and the other list still renders.
- The sidebar's pinned New event is removed; the calendar header keeps the one New event
  action.

**Month grid:**

- An accent dot marks a day with due open tasks.
- A multi-day event shows its full title on the start day and a muted `↳ title` on
  continuation days.
- Events otherwise render as today.

Undated tasks appear under No due date in By due and in their project group in By
project. Closed tasks are hidden in By due and shown muted in By project. There is no
third day view.

## Calendar

### Multi-day events

Render on every day they cover:

- `CalendarItem` stores the start date and the last covered date, so `events_on(date)` is
  a range check rather than equality.
- All-day events use the RFC 5545 exclusive `DTEND`: `DTSTART=25`, `DTEND=27` covers the
  25th and 26th, not the 27th.
- Timed events cover their start date through their end date, excluding an end exactly
  at midnight.
- `EventEnd::Duration` resolves from the start; an event with no end covers its start
  day only.
- A recurring multi-day event renders its stored occurrence's full span, with `↻` on the
  start day. This is duration rendering, not recurrence expansion.
- Tests cover the all-day exclusive end, a timed event through the next day, an end at
  midnight, no end, a duration across days, and the recurring span; the off-by-one is
  the main risk in this change.

### Recurrence

Expansion stays out of scope. The `↻` marker means "this is a series"; the stored
occurrence renders on every day it covers, but no future occurrence is generated. The
event editor shows a muted "Series · only the stored occurrence is shown" line for a
recurring event; edits apply to the whole series. PRODUCT stops claiming recurring
events. A later task expands common rules with `RRULE` + `EXDATE` and tests; a
half-expansion that ignores exceptions would be worse than the current explicit limit.

### Event categories

M11-008 adds the consumer this plan waited for: the event form reads and writes
`CATEGORIES` (comma-separated free text), the Day list shows them, and the calendar header
filters by the categories present in the loaded events. No registry, hardcoded defaults,
colors or persisted filter; D-0043 records the shape.

## Deferred

- **Per-vault theme.** Theme is a machine/user preference, like the keymap. Moving it
  into `.sic/settings.json` needs a general vault-settings precedence model, not one
  field; post-v1.
- **Event category colors.** Categories are text only until a colour consumer is designed.
- **Recurrence expansion.** Post-v1; RRULE + EXDATE, with tests.
- **Read-only external repository node.** Not worth the second content root in v1.
- **Relative repository picker.** Document `../code` instead.
- **`_project.md` rename, index note, project events.** Resolved as no.
- **Rail consolidation.** Move backlinks into the note and delete the Links pane; then
  decide whether Projects becomes a Notes filter. Both are follow-up simplifications,
  not prerequisites for this plan.

## Non-goals

- Moving events out of `.ics`.
- A plugin system or Obsidian-compatible plugin/config loading.
- Per-vault keymaps.
- Storing content in `.sic/` JSON, or making `.sic/` portable content.
- Recurrence expansion in v1.
- A second content root.
- A category registry.
- A list lens that changes the content pane.
- A separate Due/Agenda pane; task grouping lives inside Tasks.

## Implementation order

Each step has its own task file and sign-off; this doc cuts none. This lands as phase
M11 before the first release. ADRs
[D-0038](../../decisions/0038-project-page-job.md) and
[D-0039](../../decisions/0039-task-date-surfaces.md) are accepted.

| # | Change | Size | Touches |
|---|---|---|---|
| 1 | Surface rule; merge Tasks and Agenda into one pane with By project / By due | M | `SidebarPane`, `sidebar.rs`, `tasks.rs`, `panes.rs`, `render.rs`, `status_bar.rs`, `calendar.rs`, `top_bar.rs`, `palette.rs`, `commands.rs`, `app-runtime` workspace state, tests, DESIGN |
| 2 | Project diet, delete legacy project code, Open repository, tree marker and entry, shared task selection | S/M | `projects.rs`, `app_projects`, `tree.rs`, `tasks.rs`, capture, tests, DESIGN |
| 3 | Calendar Day list with due tasks, month dots, marker click | M | `calendar.rs`, `sidebar.rs`, `rows.rs`, `tasks.rs`, tests |
| 4 | Multi-day spans | M | `CalendarItem`, `calendar_view`, month/week/Day rendering, tests |
| 5 | Claims copy and the event editor's series line | S | PRODUCT, DESIGN, release notes, event editor |

Step 1 carries the surface and focus risk. Step 3 is the largest new state. Step 4 carries
the all-day end off-by-one risk. Step 2 deletes legacy project code; no migration or
release note is needed because the app has no users. Step 3 also drops the calendar
sidebar's duplicate New event; the header keeps one.

### ADRs

1. **[D-0038: Project page job](../../decisions/0038-project-page-job.md).** One project
   identity; the page is the work surface (repo, open tasks, done count, actions, no
   notes list); the legacy `type: project` path is deleted; the folder menu entry.
2. **[D-0039: Task and date surfaces](../../decisions/0039-task-date-surfaces.md).** One
   Tasks pane with By project / By due (supersedes D-0017); the Calendar Day list;
   Calendar is the one destination; the surface rule; multi-day and recurring display
   (amends D-0021).

Both are proposed; accept them before step 1.

## Acceptance evidence

The task files carry the detailed checks; the plan signs off on these:

| Step | Evidence |
|---|---|
| 1 | Five rail cells; after selecting each of Notes, Tasks, Projects and Links the open calendar or project view tab stays selected and rendered (`is_dashboard_open()` stays true) and the note tab index is unchanged; selecting Links while the calendar is open keeps the calendar; Escape from a lens returns to Notes without closing the dashboard; `ctrl-shift-c` closes the calendar; Calendar opens the calendar and the note stays in its tab; first run opens By project; an old workspace file without `task_grouping` reads as By project; By project shows every task grouped by project; By due shows only open tasks in Overdue/Today/Tomorrow/date/No due date and does not open the calendar grid; `ctrl-g` toggles between the groupings; the last grouping survives a restart; switching grouping clamps the selection and resets the scroll; By due's empty state offers Show all tasks when only closed tasks exist; the View menu and palette no longer offer Agenda. |
| 2 | The legacy parser, `Project`/`ProjectRecord`/`parse`, `ProjectRef::Legacy` and the capture fallback are gone; a `type: project` note behaves like any note and its tasks group by folder or No project; project folders carry the tree marker and offer Open project; the page shows repo, open tasks and a done count with no notes list, and closed tasks appear only in the count; page task rows toggle, set due and open the source note; the title opens `_project.md`; Open repository opens the resolved path; a dirty marker refuses a repo change. |
| 3 | The Day list shows events and open due tasks in the stated order; closed tasks do not appear; the marker toggles without opening the note; the row opens the source note; month dots mark due days; task and event load errors are independent; the empty state covers both; the refresh updates after toggles and due edits; the duplicate New event is gone. |
| 4 | All-day `DTSTART=25`/`DTEND=27` covers 25–26; a timed event through the next day covers both; an end at midnight does not cover the end date; a duration across days covers every day; an event with no end covers one day; a recurring multi-day event shows its stored span with `↻` on the start day; month, week and Day list agree; tests cover the boundaries. |
| 5 | PRODUCT no longer claims recurring events, an agenda view or legacy projects; the event editor shows the series line; DESIGN states the surface rule, the five-pane rail, the grouping, the Day list and the removal of the pinned New event; release notes describe the task grouping, tree marker and project page. |

## Risks and deliberate limits

- The surface rule changes focus and dashboard state together. A lens selection must not
  hide the calendar/project view or focus a hidden editor; test it in the UI, not only
  with a `pane` assertion.
- The Day list is click-first in v1. Keyboard task work stays in Tasks; adding a mixed
  focus model is a later task if the Day list becomes a primary surface.
- The two groupings have different filters: By due hides closed tasks, By project shows
  them muted. This is deliberate and must be stated in DESIGN and the empty states.
- Switching grouping can leave the selection on a task the new grouping does not render.
  Clamp the selection and reset the list scroll when the grouping changes. The project
  page and the Tasks pane share the task selection, so clamp it when switching surfaces
  too.
- Recurring multi-day events render their stored span, not future occurrences. The
  editor copy says only the stored occurrence is shown; do not describe it as recurrence
  support.
- Legacy project code is deleted outright. No migration is needed because the app has no
  users; a `type: project` note behaves like any other note.
- Task loading in calendar mode uses the same in-memory index pass as the panes; if that
  becomes slow, share the persistent index and watcher (already a noted shortcut).
- The project page no longer lists notes. The tree is the index; the page is the scoped
  work surface.

## Suggested next steps

1. Accept ADRs 0038 and 0039.
2. Cut M11 task files in the order above, one task per change.
3. Update `docs/PRODUCT.md` and `docs/DESIGN.md` with the claims and surface rules when
   the implementation lands.
