# ksic overhaul: one navigation model, a real project hub, friendlier tasks

Status: proposed, reviewed, no open questions · 2026-12-12 · needs one sign-off, then
lands as phase M15 (tasks M15-001…). Amends D-0036/D-0038/D-0040/D-0041 and
the DESIGN "Structure" section; each amendment gets an ADR before its task starts. Written
from the docs, the code, and a session using the app in a nested X server on a seeded vault
(screens in `/tmp/opencode/ovh/`).

## Why it feels like a mess (observed, not guessed)

1. **Six sidebar "lenses" with three different behaviours.** Notes/Tasks/Projects/Links
   swap the 248px sidebar and never touch the content area. Calendar/Garden swap the
   sidebar *and* open a tab. Clicking a project in the Projects list shows nothing: the
   page opens as a background tab, the editor stays. You cannot tell what a click did.
2. **The sidebar is asked to be a dashboard.** Task rows truncate (`Write the tokeni…`),
   project rows show a name and a count, the Day list is a strip beside a huge month grid.
   Real information has no room; the wide area is mostly empty or shows a different thing.
3. **The project page is thin and a dead end.** Repo path, `Open`, a task list. No
   description, no progress, no recent notes, no git state, no way to see what the project
   *is*. The tree, Projects pane and page all disagree on what a project is for.
4. **Plumbing leaks into the product.** `_project.md` appears in the Garden as a plant,
   in search, and as a `Compilers` tab title, and it is a file written *inside* user folders
   (a repo folder gets dirtied); `calendar/` is a visible folder in the tree; `Inbox.md` is a
   hardcoded name in two files.
5. **Tasks are Obsidian-Tasks-only and undiscoverable.** `due:2026-12-14` silently does
   nothing; the 📅 token is the only syntax and the UI never teaches it. A task row
   shows either its due date or its note name, never both. Capture has no date input.
6. **Rail overload.** Six rail icons, a hamburger menu, a "Go to note" bar, a palette and
   a tab strip: five ways to navigate, none of them primary.
7. **State has no rule.** Project marker in each folder, capture target as a constant,
   keymap and settings in the config directory, layout in `.ksic/`: four mechanisms for
   "things ksic remembers".

## Storage rules (one place for everything ksic remembers)

1. **Notes and events are the user's files**: `.md` and `calendar/*.ics`. The index
   (`index.sqlite3`, FTS5, backlinks, tasks, dates) stays a rebuildable cache outside the
   vault; it is not touched by this plan.
2. **Everything else ksic remembers about a vault is JSON in `<vault>/.ksic/`**:

   | File | Holds | Disposable? |
   |---|---|---|
   | `settings.json` | vault settings, including the capture target | no |
   | `keymap.json` | key bindings | no |
   | `projects.json` | the project registry | no |
   | `workspace.json` | open tabs, filters, layout | yes |

3. **ksic never writes marker or metadata files inside a user's project folder, and
   capture and **New task** write nothing inside a repo.** The one file it may create in a
   non-repo project is a `Tasks.md` the user asked for with **New task**. Notes the user
   explicitly creates (**New note**) are theirs, repo or not.
4. `.ksic/` is no longer "delete it and lose nothing": only `workspace.json` is
   disposable. ksic writes `.ksic/.gitignore` containing `workspace.json` so the durable
   files commit with the vault and the layout state does not. DESIGN's "delete every
   `.ksic/` file" rule is rewritten to "delete `.ksic/workspace.json`".
5. All files are written atomically (temp file, sync, rename), tolerate hand edits, and
   fall back to defaults with a visible warning when unreadable. Never overwrite a file
   that fails to parse.

**Ceiling:** keymap and settings become per vault. `shortcut:` a vault without
`.ksic/keymap.json` or `settings.json` falls back to the old config-directory file, so
existing users keep their bindings; upgrade to a global layer under the vault one if
per-vault keymaps annoy people. The old files are never deleted or moved.

## Decisions (answered)

| # | Question | Answer | Why |
|---|---|---|---|
| A | Project marker | **A central registry, `.ksic/projects.json`, plus `.git` auto-detect.** No marker file in project folders. A folder is a project if it contains `.git` or is listed in the registry. `_project.md` is discarded: no special meaning, no import, no hiding. An existing one is an ordinary note and a folder holding one is not a project until registered or a repo. ksic never creates or deletes it. | A marker inside the folder dirties repos (`git status`) and needs hiding. A registry needs none of that and most projects (repos) need no setup. One source of truth, no legacy rules. |
| B | Calendar storage | **Keep `calendar/`, hide it from the tree.** No move. | Events are user data; moving them into `.ksic/` risks losing them to a `.ksic` ignore rule. Hiding costs one filter. |
| C | Capture target | **The note you are in; else the project's `Tasks.md`; else the vault inbox** (the `inbox` setting in `settings.json`, default `Inbox.md`), the inbox surfaced on Home (see Capture). | A TODO lives where the thinking is. No per-project inbox files, no registry key, one sentence to explain. |
| D | Garden | **Demote to palette + Home link.** Code unchanged. | Secondary visualisation, not a daily destination. |
| E | Default tab on open | **Restore last-open tabs; open Home when there are none.** | Home must not override a working set; it stays one rail click away. |
| F | Keymap, settings | **Move into `.ksic/`** with read-through fallback (storage rules). | Everything about a vault lives in the vault: moving to a new machine is moving the folder. Only what exists before a vault is open stays in the config directory: the recent-vaults list, and keyring secrets (never in files). |

### `projects.json`

```json
{
  "projects": [
    { "path": "Projects/thesis", "description": "Final-year thesis, due June." },
    { "path": "Projects/compilers", "repo": "~/code/compilers", "name": "Compilers" },
    { "path": "Archive/old-repo", "hidden": true }
  ]
}
```

- `path` is vault-relative and the only required key. `name` defaults to the folder name.
  `repo` is an optional link to a repository elsewhere (D-0041 semantics). `hidden`
  suppresses an auto-detected repo from the Projects view without deleting anything.
- Auto-detect: while the vault is walked, a folder containing `.git` is a project with
  `repo` implied to be itself. Only project discovery stops at a repo (no nested
  detection); the note walk still descends, so a repo's `.md` files stay in the tree,
  search and index.
- **Repo projects have no tasks in the hub.** Capture and hub **New task** never write
  inside a repo (see Capture), so the hub hides Open tasks and Progress for a repo project
  and shows notes, events and repository state only.
- Folder rename or move updates the entry's `path` through the same pass that rewrites
  links. An entry whose folder is gone shows as "missing" with a one-click remove; it is
  never pruned silently.
- "Use as project" and "New project" add an entry; "Remove project" deletes the entry
  only, never the folder.

### Capture

**What it is.** Capture is the one-line "write this down now" box (`ctrl-n`, or "Capture
task" in the palette). You type `Call mom`, press Enter, and ksic appends
`- [ ] Call mom` to a catch-all note without opening it or leaving what you were doing.
Notes stay the source of truth; the task view simply finds the line afterwards.

**Today.** The target is routed by context (`shell/tasks.rs:376`): in a project, a magic
`<folder>/Inbox.md` that appears in every project folder (and dirties a repo); otherwise
the vault's `Inbox.md`. The name is hardcoded in two places and there is no date input.

**The model, from the user's side.** A task is a `- [ ]` line in a note. A course is a
folder of notes. So "add a TODO to a course" means "add a line to a note in that folder".
Nothing else exists: no per-project inbox, no task database, no registry key.

**Worked example: a student's semester.** Vault: `Semester/Compilers/`, `Semester/Databases/`
and so on, each with lecture notes.

1. *While reading `Compilers/Week 3.md`:* `ctrl-n`, type `Read ch.4 fri`, Enter. The line
   `- [ ] Read ch.4 📅 2026-12-18` is appended to Week 3. It is a TODO *on that note*, and
   automatically *in the Compilers project* because the note is under the folder.
2. *On the Compilers hub:* **New task** (same prompt) appends to `Compilers/Tasks.md`,
   created on first use. This is the course's own checklist, a normal note the student can
   open and edit. If the folder is a repo (`.git`), the prompt instead targets the vault
   inbox and says so, so ksic never writes to a repo (that task is not in the hub).
3. *Anywhere else* (Home, Tasks view, Calendar): the vault inbox.
4. *Seeing it:* the Tasks view filtered by the Compilers chip, the hub's Open tasks, and
   Today/Upcoming once dated. Typing `- [ ]` by hand in any note works exactly the same.

**Routing rule (one sentence, shown in the prompt as `Add to Week 3`):** the note you are
in; else the project hub's `Tasks.md`; else the vault inbox. Exception: a note or hub
inside a repo routes to the vault inbox, and the prompt says so, so a repo is never
written. "The note you are in" is the active tab only; on a view tab it is the inbox.

**Direction:**

- **Vault inbox is a setting:** `settings.json` → `"inbox": "Inbox.md"`,
  vault-relative, any note, created on first use. The palette gains "Open inbox". The two
  hardcoded `"Inbox.md"` sites (`shell/mod.rs:109`, `shell/rows.rs:187`) read it.
- **The per-folder `Inbox.md` goes away.** Existing ones stay as ordinary notes and
  their tasks still count; ksic just stops creating them.
- **Active note unsaved?** Capture saves it first through the normal save path and
  refuses with the error shown if that fails. `shortcut:` appends to the file, not the
  editor buffer; upgrade to buffer insertion if saving mid-edit proves annoying.
- **Date and priority on the way in** (see Tasks): `Call mom fri` writes the 📅 token, so
  dated captures show in Today/Upcoming at once and never rot.
- **Home Inbox card = the triage queue.** Open undated items from the vault inbox with the
  existing row actions: toggle done, set date (picker), open source.
- **Rows:** a task's source note is hidden only for the vault inbox (compare to the setting,
  not the literal).
- Safety kept as is: refuse when the file changed between read and write; errors show under
  the prompt and keep the typed text.
- Cut, so it does not creep back: `projects.json` `capture` key, sibling inbox notes, any
  extra project-membership rule. Follow-ups if missed: "Move to…" (relocate a task line to a
  chosen note) and typing `@note` in the prompt to pick another target.

## Target model

> **The sidebar navigates. The main area shows. Everything in the main area is a tab.**

- **Sidebar = Notes tree only.** No switcher, no second lens. Search is a palette mode
  (one search surface, not two). Selecting a folder or note never opens something else
  behind your back.
- **Views are tabs** opened from the rail, the palette or a link: Home, Tasks, Calendar,
  Projects, Garden. A tab is a note or a view; order persists in `workspace.json`.
  No single "dashboard slot", no `showing_view` flag.
- **Tab identity:** each view kind is a singleton (opening Tasks again focuses it); a
  project hub is one tab per project folder; a note is one tab per file.
- **Rail = five cells:** Notes (toggles sidebar), Home, Tasks, Calendar, Projects.
  Garden is palette-only. The Links pane is deleted. The hamburger menu stays for app
  actions only, not navigation.
- **Right panel (toggle, per active note):** Backlinks and Outline. Replaces the Links
  pane and the lens that fought the editor for the sidebar. It exists only while a note
  tab is active; on a view tab it is hidden (not closed) and returns with the same
  open/closed state when you go back to a note.
- **Home** answers "what now?": Today (tasks due today/overdue + events), the Inbox card,
  recent projects, recent notes, and a quiet footer link to the Garden (its only entry
  besides the palette). No pinning: recency is enough and needs no new state.
- **Navigation hierarchy:** rail and palette are the primary ways in; the tab strip is
  where you are; "Go to note" stays as the palette's note mode, not a second bar.

This deletes the lens/dashboard distinction in `app-ui` (`showing_view`, `project_open`,
`calendar` tab special-casing, DESIGN's "lens vs destination" rule) and replaces it with
one `Tab` enum.

## One model: items

Projects, tasks and calendar share one model so they stop feeling like three apps.

- **An item** is a task (a `- [ ]` line in a note) or an event (an `.ics` file in
  `calendar/`). Both have a title, an optional date, and an **anchor**.
- **One attachment rule:** an item belongs to the project that contains its anchor. A
  task's anchor is the note it is written in; an event's anchor is its link, which is a note
  or a folder (as shipped, D-0040/D-0043). Project lookup is the same longest-path-prefix
  match for both. There is no second rule.
- **One entry point:** the capture prompt creates both. A time of day or a range
  (`Exam fri 14:00-16:00`, `Lab 2pm`) makes an **event**; otherwise it is a **task**
  (`Read ch.4 fri`). The live preview names the kind: `Task · Fri 18 Dec` or
  `Event · Fri 18 Dec 14:00–16:00`. A lone time means one hour; the event form edits
  details, categories and recurrence. The anchor is the note you are in, the hub's folder
  on a hub, none elsewhere.
- **One date input:** the natural parser and the picker serve tasks and events alike.
- **One row anatomy** (a single `app-ui` component): marker (checkbox for tasks, time for
  events), title, `project · note`, date. Home, Tasks, the Calendar Day panel and the hub
  use it; the title never truncates before the metadata.
- **One view per question:** Tasks (what is open), Calendar (when), project hub (what is
  this course). All three read the same items.
- **Kept deliberately separate:** tasks stay text in notes, events stay `.ics`. Moving
  events to Markdown would lose recurrence and time-zone handling and break the
  iCalendar-is-truth promise.

## Projects: from a thin page to a hub

A project is a folder known to `projects.json` or by its `.git`. No new entity, no
database, nothing written in the folder. The hub is its work surface, opened as a tab
(Projects view = the list; each project = its own tab).

Hub layout (top to bottom, one scrolling column, no sidebar dependency):

1. Header: title, path, actions: New note, New task, New event.
2. **Overview**: the registry `description` (editable in place, writes `projects.json`),
   and below it the folder's `README.md` rendered read-only if it exists. Empty state:
   "Add a short description".
3. **Progress**: `n of m tasks done` with a bar; next due task. Not shown for repos.
4. **Open tasks** (inline toggle, due-date edit, source note shown). Not shown for repos.
5. **Events**: upcoming events anchored in the project (linked to the folder or a note in it).
6. **Recent notes**: last 8 edited notes under the folder (answers "where was I?").
7. **Repository**: path, Open, plus read-only git status: branch, dirty count,
   ahead/behind, last 3 commits (re-enables the `app-git` snapshot D-0041 removed). Hidden
   when there is no repository.

Projects list view (main area, not the sidebar): one row per project with open-task
count, next due, last activity, repo branch/dirty. Sort by last activity. Search box.
Empty state: "New project" and "Use folder as project".

## Plumbing, made clean

`calendar/` and `.ksic/` are filtered in the tree builder and the note walk and never
surface as a note, plant, search hit or tab title. Project tabs are titled by the project
name. `_project.md` is not filtered: it becomes an ordinary note when the marker is
dropped in M15-007. M15-001 does the first part now and it is the final form.

## Tasks: friendlier input, same files

Files stay Obsidian-compatible (📅/⏳ emoji tokens, checkboxes). Changes:

- **Read** `due:YYYY-MM-DD` and `[due:: YYYY-MM-DD]` (Dataview style) as due dates, so
  hand-typed dates work; the app never writes them, it normalises to 📅 on edit.
- **Capture** (palette and Home) parses natural input in one pass and writes
  `- [ ] Call mom 📅 2026-12-18`. Shows the parsed date as the user types so the syntax
  teaches itself. Grammar, kept small and dependency-free:
  - `today`, `tomorrow`, weekday names (`fri`: the next one strictly after today),
    `in Nd`/`in Nw`, `MM-DD` (next occurrence, rolls to next year if passed), `YYYY-MM-DD`.
  - `!high`/`!med`/`!low` set ⏫/🔼/🔽.
  - **Trailing-token rule:** tokens are read from the end of the line, one at a time, in
    any order (`Call mom fri !high` = date + priority), and reading stops at the first
    word that is not a token. At most one date, one time or range, and one priority are
    taken; a repeat stays in the title. `Call mom fri` parses, `Fri night party` does not.
  - **Times:** `14:00`, `2pm`, `2:30pm`, and ranges `14:00-16:00`, `2-4pm`. A bare number
    is never a time. A time with no date means today. A lone time is an event of one hour.
  - **Dates are unambiguous:** `MM-DD` must be zero-padded (`12-05`), so `Read 12-5` and
    `Read ch.4` stay titles.
  - Anything unrecognised stays in the title. Escape the parse with a leading `\`. The
    live preview always shows what was taken before Enter.
- **Due-date picker** on a task row: Today / Tomorrow / Next week / pick, plus clear.
  Replaces the `d` + typed-text flow (keep the key).
- **One Tasks view in the main area** with filters, not two groupings: Today, Upcoming,
  Overdue, No date, Done, and a Project filter chip. Rows have room: title, due, project,
  note. Replaces By project / By due and the Day-list-as-sidebar duplication; By project
  remains as a group-by toggle. Filter and group choice persist in `workspace.json`.
- Rows use the shared item row (see One model); the metadata wraps below at narrow widths.
- Priority is a mark only; no statuses, no kanban.

## Calendar

- Calendar becomes a main-area tab with the **Day panel inside it** (right column), so the
  month grid and the day's tasks/events are one surface, not a strip in the sidebar.
- Month cells list up to 3 items (events and due tasks) then `+n`. Today stays accent.
- Keep categories, link picker and recurrence marking as shipped (D-0043); no scope growth.
  The link picker lists projects from the registry and `.git` detection instead of the
  `_project.md` marker (`shell/calendar.rs:518`). The event form uses the shared date
  input and shows events with the shared item row.

## What gets cut or demoted

| Item | Fate |
|---|---|
| Links pane | Deleted; Backlinks/Outline in the right panel |
| Projects sidebar pane | Deleted; Projects view tab |
| Tasks/Calendar sidebar panes | Deleted; main-area views |
| Garden rail cell | Palette + Home link; code unchanged |
| `_project.md` | Discarded; replaced by `.ksic/projects.json` + `.git`. Existing files become ordinary notes, never touched |
| Hardcoded `Inbox.md` | the `inbox` setting |
| `calendar/` visible in tree | Hidden; files unchanged |
| `showing_view` / `project_open` / lens rule | Replaced by one `Tab` enum |
| DESIGN: "lenses", pane rail with six cells, `.ksic/` disposable | Rewritten |

Not touched: editor, Live Preview, vault/index/atomic-write rules, link rewriting, sync
dormancy, SQLite index, action names (new ones are added, old ones alias), and no user note
or event file moves. Nothing is deleted or rewritten except by existing atomic task edits.

## Delivery plan (tasks, in order)

Each task is one session and one mergeable change, with its own acceptance and an X11
screenshot where it touches UI. ADRs first: **D-0045** (navigation model, amends DESIGN),
**D-0046** (project hub and registry, amends D-0036/D-0038/D-0041), **D-0047** (item
input and the shared row), **D-0048** (`.ksic` storage rules, capture setting).

| Task | Title | Outcome |
|---|---|---|
| M15-001 | Plumbing hidden | `calendar/` and `.ksic/` hidden from tree, Garden, search and tab titles. `_project.md` keeps working as the marker until 007 replaces it, then becomes an ordinary note. |
| M15-002 | `.ksic` storage | `settings.json`, `keymap.json` read from `.ksic/` with fallback to the old config files; `.ksic/.gitignore`; the `inbox` setting replaces both hardcoded `Inbox.md` sites; palette "Open inbox". Tests: fallback, unreadable file keeps defaults, atomic write. |
| M15-003 | One `Tab` enum | Notes and the existing destinations are tabs (singleton rules above); delete `showing_view`/`project_open` and the lens rule; last-open tabs restore, and with none the app opens the current default until Home lands in 009. The Tasks/Calendar/Projects sidebar panes stay until 004-007 replace them; the "sidebar = Notes tree only" rule is true from 007. Behaviour parity, tests ported first and split per view. |
| M15-004 | Tasks view in the main area | Filters (Today/Upcoming/Overdue/No date/Done), project chip (fed by the one project-lookup function; it reads `_project.md` today and the registry after 007, so the chip needs no change), group-by toggle. Introduces the shared item row (tasks first). Sidebar Tasks pane removed. |
| M15-005 | Task input | `due:` read support, natural-language capture with live preview, date picker (the one shared date input, a reusable component, also used by 006 and 010), priority mark; capture routes to the active note, then the inbox (hub `Tasks.md` joins in M15-007); per-folder `Inbox.md` no longer created. Proptests for the parser; test: capture in a note appends to that note. |
| M15-006 | Calendar tab with Day panel | Day list moves into the tab and uses the shared item row for events and tasks; month cells show items and `+n`. The event form switches to the shared date input from 005. Sidebar Calendar pane removed. |
| M15-007 | Projects registry, view and hub | `projects.json` + `.git` auto-detect; list view and hub per the layout above; rename/move updates paths; "missing" state. Sidebar Projects pane removed. Hub **New task** appends to `<folder>/Tasks.md` (vault inbox for repos). The event link picker and project lookup read the registry, not `_project.md`; fixtures with `_project.md` now open it as an ordinary note. |
| M15-008 | Repo status in the hub | Reintroduce the read-only `app-git` snapshot (branch, dirty, ahead/behind, 3 commits) in a background load; amends D-0041. |
| M15-009 | Home tab, right panel, rail | Home as the empty-state tab with the Inbox card; Backlinks/Outline panel replaces Links; rail reduced to five; Garden to palette. |
| M15-010 | Events from the prompt | Capture creates an event when the input has a time or range (preview names `Task`/`Event`); anchor is the active note, the hub folder, or none; written through the existing `write_calendar_event` path. Proptests for time/range parsing; test: `Exam fri 14:00-16:00` in a course note makes a linked event, `Read ch.4 fri` makes a task. |
| M15-011 | Docs and hardening | PRODUCT, DESIGN, README, PLAN rewritten; keymap aliases; `/graphify . --update`; hardening pass over the new surfaces. |

Order logic: 001 is cheap and visibly helps now; 002 fixes where state lives before views
depend on it; 003 is the structural change everything else needs; 004-007 each remove one
sidebar pane so every merge leaves the app coherent; 008 is isolated behind 007; 009 lands
last because it needs every view to exist.

## Gate

A new user, with no docs, can: open a vault for the first time and land on Home; capture `Call mom fri` and
see it in Today/Upcoming; capture `Exam fri 14:00-16:00` inside a course note and see a
linked event in Calendar and in that course's hub; create a project and see its hub with description, progress,
tasks, events, recent notes and git status; link an event to it from the Calendar tab;
open Tasks, Calendar and a project side by side as tabs without losing the open note; and
see no `calendar/` or `.ksic/` in the tree, Garden or search, and no ksic-created marker file in any project folder. A repo folder
turned into a project, and capture or hub **New task** used from it, leave `git status`
clean. Reopening the app restores the same
tabs. `./scripts/check.sh` green; X11 screenshots recorded in each task log.

## Risks

- **Biggest:** M15-003 touches the shell's core state (`mod.rs` is 1.3k lines, `tests.rs`
  10k). Mitigation: behaviour-parity task with no visual change, tests ported first.
- **Durable state in `.ksic/`:** a user who ignores the whole directory loses settings,
  keymap and registry. Mitigation: the generated `.ksic/.gitignore` ignores only
  `workspace.json`; repos are re-detected from `.git`, so the worst loss is manual marks
  and descriptions; DESIGN documents which files are durable.
- **Per-vault keymap:** a new vault starts without your bindings. Mitigation: fallback to
  the old config files (storage rules).
- **Parser surprises:** natural-language capture can misread a title, or pick the wrong
  kind (task vs event). Mitigation: live preview names the kind and date before commit,
  trailing-token-only rule, `\` escape, proptests.
- **Registry drift:** folders renamed outside ksic orphan entries. Mitigation: "missing"
  state with an explicit remove; never auto-pruned.
- **Discarding `_project.md`:** after M15-007 a non-repo folder that was a project only
  through its marker stops being one until re-added with "Use folder as project" (one
  click each; nothing is lost, the note stays). Accepted: the project list is short and
  the alternative is a permanent legacy rule. The release note says so.
- **Scope creep:** a kanban board is explicitly out; a priority mark, not statuses.

## Resolved checks and non-goals

- **`.ics` todos:** checked. `CalendarTodo` only maps tasks to `VTODO` for the dormant
  CalDAV code; no UI or CLI path calls it. The Tasks view has exactly one source:
  checkboxes in notes. Nothing to decide.
- **Gating the dormant sync stack:** dropped. `app-ui` does not depend on `app-sync`
  (OpenDAL and keyring are already outside the desktop binary); only `libdav` in
  `app-calendar` is dormant weight, which is too small to justify a feature flag now.
- **Capture follow-ups:** "Move to…" triage and choosing a target from the prompt.
