# Tasks and projects: diagnosis and rebuild plan

Status: accepted and shipped as M10 · 2026-12-10 · release-blocking for the first public
release. This re-sequences the plan: M10 lands before the first release and before M9
(Live Preview); M9 stays a post-release spike. It does not change M0–M8 history.
Scope: `app-core` task parsing and index, `app-projects`, `app-git` snapshots, and the
`app-ui` Tasks, Agenda and Projects surfaces. This file changes no code and cuts no
task files.

## Short version

The task parser and the checkbox round-trip are solid. The project layer on top is the
problem: a project is a note *about* a project, and the only bridge from a task to a
project is a hand-typed `project:` token that the app never writes. Create a project and
the page is read-only and mostly empty; there is no action to link a repo, add a
milestone, or create a task. That is the dead end.

Recommendation: **cut the mini issue tracker, keep the workspace.** Delete milestones,
owners, the board, the timeline, forge follow-ups, and the task `project:`, `repo:` and
`follow-up:` metadata. Rebuild a project as **a vault folder with one `_project.md`
note and an optional repo path**. Notes and tasks belong to a project because they live
in the folder. The project page becomes a filtered, actionable view of those files, not
a second data store.

This deletes more than it adds. It keeps what already works (notes, checkboxes, agenda,
the read-only git snapshot) and removes the layer that promises project management but
cannot deliver it.

## Release framing

The first release should feel like Obsidian with a calendar and a few productivity
extras, not a mini issue tracker. The core is: open a vault, read and write Markdown,
search, link notes, keep a calendar, and see tasks. The extras are due-date editing,
project folders that group notes and tasks, and one optional repo status line.

The current project layer cannot ship as "complete": it offers milestones, owners, a
board, a timeline and forge follow-ups, none of which can be created or edited from the
UI, and its only task-to-project link is invisible in the files. This plan removes that
layer and makes the remaining model obvious from the folder tree.

The recommended order is **M10 before the first release, M9 (Live Preview) after it**.
M9 is a large, spike-gated editor migration; it should not hold the release that makes
tasks and projects coherent. If the first release must keep M9 first, ship a v0.4 with
M10 and leave the "1.0" label for later. Do not ship the current project page as
complete. Re-ordering the phases changes `docs/PLAN.md`, so it needs sign-off before the
M10 task files are cut.

If the release is still too large, take Option A below: cut the Projects pane entirely
and keep notes, Tasks, Agenda and Calendar. That is a valid Obsidian-like app. Do not
patch the current model (Option C).

## Product test

A new user should be able to do this without opening a text editor or reading docs:

1. Open a vault.
2. Create a note, write a checkbox, and capture a task.
3. Open a project folder and add a note and a task from it.
4. Set a due date on a task and see it in Agenda.
5. Link a repository and see its branch and dirty count.
6. Move a note into the project folder from the Notes tree and see its tasks join the
   project.
7. Rename the folder and see the project follow it.

If any step needs a hand-typed tag, a hidden field, or a YAML editor, the release is
not done.

## What the app does today

| Surface | Key | What it shows | What it is for |
|---|---|---|---|
| Tasks | `ctrl-t` | Every checkbox in the vault, flat, with inline metadata | See all tasks |
| Agenda | `ctrl-g` | The same tasks grouped by due date; also swaps the content pane to the calendar | See work by date |
| Projects | `ctrl-shift-b` | A list of notes with `type: project` and a status | Find a project |
| Project page | `Enter` on a project | Header, List/Board/Timeline switch, owners, milestones, repositories, tagged tasks, commits | View one project |
| Calendar | `ctrl-shift-c` | Month/week grid and a day list | Events, not tasks |
| Follow-ups | `ctrl-shift-r` | Resolves GitHub links and completes matching tasks | Forge integration |

The data looks like this:

```markdown
- [ ] Ship parser 📅 2026-12-01 project: Sic repo: sic follow-up: https://github.com/o/r/pull/1

---
type: project
title: Sic
status: active
owners: [alice]
repos: [../sic]
milestones:
  - name: Parser
    due: 2026-12-01
    done: false
---
```

The intended loop from `docs/PRODUCT.md` is: turn a line into a task → see it in the
agenda → track it in a project linked to a repo. The first two steps work. The third
depends on metadata the user has to know and type by hand.

## The failure in one line each

- **Tasks** have a good file model and a weak view: one flat list of every checkbox,
  no grouping by project, no source note in the row, no in-app due date, and capture
  always lands in the vault Inbox regardless of where the work is.
- **Projects** have a weak model and a read-only view: a YAML note whose fields only a
  text editor can change, with tasks attached by an invisible tag.
- **The link breaks easily.** `project:` is a single token, so a project named
  `My Project` cannot be matched by title; only a single-word file stem can match.
  Renaming the note changes the stem and detaches tasks. Two projects with the same
  title or stem claim the same tasks.
- **Three task views have no distinct job.** Tasks is a flat list, Agenda re-groups the
  same rows by date and also changes the content pane, and the project page filters the
  same rows by tag. The user has to know which surface to open.
- **The project page is a report, not a tool.** It is read-only; the only editor is the
  underlying note, opened with `e`. Board columns are checkbox states, the timeline
  shows milestones only, and neither shows the actual work.
- **The repo is a string with no relationship to notes.** It is a raw `repos:` path,
  with no picker or validation until the page loads. Tasks carry a separate `repo:`
  string that is never resolved.
- **The automation is hidden and expensive.** Follow-ups add another syntax, an
  environment token, network I/O and `octocrab`/`tokio` to `app-git`, then complete
  tasks on refresh when a PR closes. It is a second product inside the first one.
- **The maintenance cost is real.** The project page, three view modes, board,
  timeline, forge, follow-up loader and their tests are all in the tree, and they keep
  the old model alive.

## Options

| Option | What it means | Cost | Result |
|---|---|---|---|
| **A. Cut projects** | Delete the Projects pane, project model, forge and task metadata. Keep notes, Tasks, Agenda and Calendar. | Smallest | Clear editor with tasks, but no folder/repo grouping |
| **B. Rebuild as a project workspace** (recommended) | Project is a folder; one marker note; one optional repo; notes and tasks belong by location. Delete the tracker UI and metadata. | Medium; mostly deletions | The app the product claims: a repo, its notes and its tasks in one place |
| **C. Patch the current model** | Add a project editor, milestone editor, repo picker and a task metadata picker; keep the YAML page and tag matching. | Largest | More controls over a model that still has two representations and an invisible link |

Option B is the lazy complete change: it answers "what is a project for?" with a place,
not a schema, and it removes the parts that make the current feature feel broken.

## Recommended model

> A project is a folder in the vault that holds a repository, its notes, and its tasks.
> One note describes it; everything else is just files in the folder.

```text
Projects/
  sic/
    _project.md        # marker note; normal Markdown, optional repo path
    Inbox.md           # captured tasks, created on first capture
    parser-notes.md
    release-checklist.md
```

A repo can live outside the vault; the note only stores the path:

```text
~/code/sic             # linked by repo: in Projects/sic/_project.md
```

Rules:

- A folder containing `_project.md` is a project. The exact filename is the marker. The
  folder path is the identity, so renaming or moving the folder keeps notes and tasks
  attached. The display title is the folder name; rename the folder to change it.
- Any folder can be marked as a project. New projects default to `Projects/<name>/`,
  but no convention is required.
- `_project.md` is a normal note. Its only reserved frontmatter key is an optional
  `repo:` string. There is no `type`, `title`, `status`, `owners`, `milestones` or
  `repos` contract. A note with old `type: project` fields inside a project folder is
  just a note; the folder wins.
- One repository per project. A native folder picker writes the path. A path inside the
  vault is stored relative to the vault root; anything else stays absolute.
- Every `.md` under the project folder is a project note, excluding `.trash/` and hidden
  folders; the marker note counts too, though the notes list hides it. Every checkbox in
  those notes is a project task. Tasks outside a project folder group under "No
  project". No `project:` tag is written, and none is needed to attach a task.
- Milestones are tasks with due dates. Owners are prose in `_project.md`. The board and
  timeline are gone; they had no work of their own.
- The project page is a view over the folder's notes and tasks. It has actions, not
  state of its own.
- There is no project status. A project exists while its folder exists. If a status is
  needed later, add one field then, not a workflow now.
- Projects do not nest. A second `_project.md` below a project is ignored and reported
  in the Projects pane error list; its folder belongs to the nearest ancestor project.
- Existing `type: project` notes outside a project folder stay readable as **legacy
  single-note projects**. The title comes from the note, the repo from the first
  `repos:` entry, and the tasks are the checkboxes in that note. A folder project wins
  over a legacy note inside it.

## Proposed UX

### Surfaces

| Surface | Key | Job |
|---|---|---|
| Notes | tree | Files and folders; create, rename, move, trash; **Use as project** on a folder |
| Tasks | `ctrl-t` | Daily work: open tasks grouped by project, with due date and source note |
| Agenda | `ctrl-g` | Open tasks grouped by due date, calendar grid beside it |
| Calendar | `ctrl-shift-c` | Events |
| Projects | `ctrl-shift-b` | Project folders; open a project page |
| Project page | `Enter` | One folder: repo status, actions, tasks, notes |
| Palette | `ctrl-shift-p` | Every command; `ctrl-p` for notes |

The split is now obvious: **Tasks** is the workbench, **Agenda** is the date plan,
**Projects** is the folder list, and the **project page** is one folder. No surface is a
second copy of another.

### Projects pane

- Rows are alphabetical by title, case-insensitive, path as the tie-break. Each row is
  `title · 3 open · 5 notes`; a legacy row is marked `legacy` instead of the note count.
- If two projects share a title, the row shows the project-relative folder path.
- `Enter` opens the project page. The existing `j`/`k`/`Home`/`End` selection stays.
- The pinned **New project** action prompts for a name, creates
  `Projects/<name>/_project.md` with a `# <folder name>` body, and opens the page.
  Errors stay in the prompt footer.
- Empty state: "No projects" · "Create one, or use an existing folder."
- A malformed or nested marker is a danger row below the list, with the path and a
  short reason. One bad marker never hides the other projects.
- Renaming, moving or trashing a project folder stays in the Notes tree. The Projects
  pane follows. The open project page and its repo status follow a rename or move to the
  new path, or close back to the list if the folder is gone; never show a stale page.
- The Notes tree gains **Move to folder…** on note and folder rows. One prompt takes an
  existing vault-relative folder path (empty for the vault root); the entry keeps its
  name and moves with `Vault::rename`. It refuses a folder moving into itself or a
  descendant, and it does not rewrite wikilinks, same as Rename. Moving a note into or
  out of a project folder changes its project membership; moving `_project.md` out ends
  the project.

### Project page

Header: `‹ Projects` back control, the folder-name title, the muted folder path, and a
close control. Actions on the right: **New note** and **New task**. The Repository row
carries **Link repository** when none is linked. At narrow widths the header wraps; it
never clips.

Sections, top to bottom:

1. **Repository** — one row, with the declared path muted below it. When linked:
   branch, changed count, ahead/behind, and the last commit as `abc1234 message`; a
   conflict count is danger. A context menu offers **Change repository** and **Remove
   repository**. When unlinked: "No repository linked" with **Link repository**. A bad
   or missing path is a danger line; notes and tasks still work.
2. **Tasks** — the same rows as the Tasks pane, open first and closed dimmed. `Space`
   toggles, `Enter` opens the source note, `d` sets a due date, `shift-d` clears it, and
   the context menu mirrors all four. Empty state: "No tasks yet" · "New task".
3. **Notes** — every `.md` under the folder except `_project.md`, sorted by path. Rows
   show the basename, with the project-relative folder when names collide. Click opens a
   note tab; the context menu offers Open and Open in new tab. The project tab stays in
   the strip. Empty state: "No notes yet" · "New note".

Other rules:

- `e` opens `_project.md` as an ordinary note; the project tab stays in the strip.
- **Back** returns to the Projects pane and closes the project view tab. **Close**,
  `Escape` and the tab close control close the view and activate the previous note tab;
  with no previous note, they show Notes.
- **New note** prompts for a name, creates the note at the project folder root, and
  opens it in a note tab. It does not accept a path; use the vault tree for subfolders.
- **New task** prompts for a title and appends to the project's `Inbox.md`, creating it
  on first use. The page and Tasks pane refresh. A dirty `Inbox.md` refuses the write
  with the existing unsaved-note message.
- **Use as project** is on the folder context menu in the Notes tree, and in the palette
  as a one-line folder-path prompt for keyboard users. It creates `_project.md` in
  place, without moving notes, then opens the project page. It is hidden for a folder
  that is already a project, and refused for a folder inside a project ("Projects do not
  nest.").
- **Legacy page:** show the title, the note path, the note's tasks and the repo from
  the first `repos:` entry, plus one banner: "Legacy project note. Move it into its own
  folder to use folder projects." Hide New note, New task and Link repository in the
  page and the palette; tasks still toggle and take due dates.

### Tasks pane

- Tasks grouped by project folder; open tasks first. Group headers carry the project
  title and the open count; **No project** is last. Legacy project notes form their own
  group.
- Within a group: open tasks first by due date then source order; closed tasks follow,
  dimmed. Closed tasks stay visible so `Space` can undo a mistaken toggle without
  opening the note. Agenda still hides closed tasks.
- Each row shows the title, then due/scheduled/priority, then the source note's
  basename. Omit the source note when it is the project's `Inbox.md` (it adds nothing).
  Do not show `project:`, `repo:` or `follow-up:`; the parser still strips them from
  titles.
- `↑`/`↓`/`Home`/`End` move between task rows and skip group headers. `Space` toggles,
  `Enter` opens, `d` sets a due date, `shift-d` clears it. Click opens; the context menu
  mirrors all actions.
- Empty state: "No open tasks" · "Capture task". If only closed tasks exist, say so and
  keep the capture action. The status bar counts open tasks, not headers or closed rows.

### Agenda

Unchanged in shape: open tasks grouped by due date, with the calendar grid beside it.
It is the date plan, not a duplicate of Tasks. Closed tasks stay hidden. The same
`Space`, `Enter`, `d`, `shift-d` and context-menu actions work on the selected row.

### Capture

`ctrl-n` is the one capture path:

1. If a project page is open, capture into that project's `Inbox.md`.
2. Else, if the active note is inside a project folder or is a legacy project note,
   capture into that project's `Inbox.md` (or the legacy note itself).
3. Else, capture into the vault's `Inbox.md`.

The prompt names the target: **Capture task in Projects/sic/Inbox.md** or **Capture a
task in Inbox.md**. The user never has to guess where it went. The existing dirty-buffer
and stale-file guards stay; an empty title cancels without writing.

### Due dates

- `d` on the selected task opens one palette prompt: **Due date for "Ship parser"**,
  placeholder `YYYY-MM-DD`, prefilled with the task's due date or today when it has none.
  Enter sets it; Escape cancels.
- `shift-d` clears the due date. The context menu offers both.
- Only the `📅` token on that task line changes. The writer reads the note from disk,
  finds the task by start and title, and rewrites the line; everything else stays
  byte-identical. It inserts before the line ending, preserves other metadata, and uses
  the note's existing CRLF or LF ending.
- A dirty open note refuses with the same message as a task toggle. A stale line
  refuses and refreshes the list. No full-vault rescan is added for this write.

### Repository

- One local clone per project; a second repo is another project. Remote URLs are not
  resolved and forge integration is cut.
- **Link repository** opens the native folder picker. A folder that does not resolve to
  a git repository is refused with an inline danger line; nothing is written. A valid
  path is written with one preserving frontmatter setter: insert or replace only
  `repo:`, keep every other key and the body unchanged. The path is quoted.
- Status is context, not a file browser: branch, changed count, ahead/behind, last
  commit. No commit list, no per-file list, no source browsing.
- No fetch, pull, push or forge writes. Network and git writes stay with the user's
  `git` CLI (D-0028).
- **Change repository** rewrites the key; **Remove repository** deletes it. Both use the
  same setter and reload the status.

### Keyboard and palette

| Action | Fast path | Other paths |
|---|---|---|
| Open project | `Enter` in Projects | Click row |
| Create project | Palette · New project | Projects pane action |
| Use existing folder as project | Palette · Use folder as project | Folder context menu |
| New note in project | — | Page header; palette while open |
| New task in project | — | Page header; palette while open |
| Link / change / remove repository | — | Repository row / repo context menu; palette while open |
| Set due date | `d` on a task | Task context menu; palette while a task is selected |
| Clear due date | `shift-d` on a task | Task context menu; palette while a task is selected |
| Toggle task | `Space` | Task context menu |
| Open task source | `Enter` | Click; task context menu |

The palette mirrors every project-page action while a project is open, so a keyboard
user never needs the header buttons. The palette and headers share the same handlers.
No surface prints shortcut hints.

### Empty and error states

| State | What the user sees |
|---|---|
| No projects | "No projects" · create one or use a folder |
| Project with no tasks | "No tasks yet" · New task in the header |
| Project with no notes | "No notes yet" · New note in the header |
| Project with no repo | "No repository linked" · Link repository |
| Repo status loading | "Reading git status…" muted; notes and tasks work |
| Repo path missing | Danger line with the path; Change / Remove remain; notes and tasks work |
| Picker selects a non-git folder | Footer danger line; no write |
| Nested marker | Danger row in Projects: "Nested project marker ignored: path" |
| Malformed marker | Danger row with the file path and parse reason |
| Project folder deleted while open | Page returns to the project list with a muted "Project not found" line |
| Tasks failed to load | Projects still list; task counts are omitted and the task sections show the retry row |
| Move to folder collides | Footer danger line; no file changes |
| Dirty note on toggle or due date | Refusal notice; the file is untouched |
| Stale task line | Refusal notice; the list refreshes |

## Data, index and performance

- There is no database at the vault core. The index is one SQLite file in the app data
  directory, keyed by the vault root; deleting it costs a rebuild only. No MySQL, no
  JSON/protobuf store, no second source of truth.
- What lives where:

  | Data | Lives in | In git? |
  |---|---|---|
  | Notes, tasks, projects, calendar | vault `.md` / `.ics` | Yes; this is the vault |
  | Search, link and task index | app data `index-<hash>.sqlite3` | No; derived, binary, rebuilds |
  | Settings and keymap | config `settings.json` / `keymap.json` | Optional, user-managed |
  | Open tabs, active note, folded folders | vault `.sic/workspace.json` | Yes; small, readable and diffable, travels with the vault (Obsidian's `.obsidian/workspace.json` equivalent) |

  Obsidian does not use SQLite: its public model is Markdown plus `.obsidian/` JSON, and
  its metadata/search cache is in memory, rebuilt from the files. sic's SQLite index
  plays the same role as that cache; it is not a second source of truth. A single
  `vault.*` bundle is an export/import feature, not the live store: it either duplicates
  the Markdown or commits a binary cache, and both make git worse.
- Workspace state is plain JSON in the vault and versionable: tabs in strip order, the
  active tab and folded folders. It is written atomically on each change, restored on
  open (missing notes are skipped), and `.sic/` stays out of the note walk, tree and
  index. A malformed file falls back to an empty workspace; it never blocks opening a
  vault. No protobuf and no binary state: the file is meant to be read and diffed.
- Files stay the truth; SQLite stays disposable. The task table drops the `project`,
  `repo` and `follow_up` columns and the `tasks_project` index in one migration. A
  rebuild from files produces the same result.
- Project discovery is one index query for notes named `_project.md`; no directory
  walk. A handful of marker notes are read and parsed.
- Projects and tasks load in one background pass when the Tasks or Projects pane opens;
  the other pane reuses the result. Do not scan the index twice for the same view.
- Task grouping is computed once per task load: map each task path to its nearest
  project folder (or legacy note), then build headers and rows. No filesystem call per
  row or per frame. The Tasks/Agenda lists stay virtualised with headers included in
  the row model.
- Repo status runs on the background executor, only for the open project, and ignores
  stale results. Opening a project never blocks on git.
- A toggle or due-date write reads one note and writes one note; the list refresh stays
  on the existing background rescan. That rescan is a named ceiling; do not add a second
  one.
- The project page is a simple scroll column, not a virtual list; the vault tree and
  Tasks/Agenda panes stay virtualised. A folder with thousands of notes would make the
  page heavy; virtualise the page only if real projects reach that size.
- No new dependency. `octocrab` and `tokio` leave `app-git`; the remaining git path is
  `git2` read-only snapshots.

## What gets deleted

| Delete | Where |
|---|---|
| New-project `type: project` schema, owners, milestones, multi-repo fields, status sort | `app-projects`, `docs/decisions/0027-project-frontmatter.md` superseded; legacy `type: project` read-only fallback remains |
| Project page List/Board/Timeline modes, milestone, board, timeline, owners and commit-list sections | `app-ui/src/shell/projects.rs`, `rows.rs` |
| `ProjectView`, `project_view`, `project_milestone_selected`, `timeline_anchor`, `task_belongs`, `board_column`, `timeline_months`, `dated_milestone_indices`, `milestone_anchor` | `app-ui/src/shell` |
| `project:`, `repo:`, `follow-up:` from task display, row details and index queries | `app-ui/src/shell/rows.rs`, `app-core/src/index.rs`, `app-core/src/task.rs` metadata storage; parser shim keeps stripping them |
| Forge, GitHub resolution, auto-completion, `octocrab` and `tokio` | `app-git/src/forge.rs`, `app-git/Cargo.toml`, `app-ui/src/shell/panes.rs`, `render.rs` |
| `FollowUpLoad`, `FollowUpView`, `follow_ups_message`, `RefreshFollowUps`, `ctrl-shift-r`, the `followups` action | `app-ui/src/shell`, keymap docs |
| GitHub token path: `SIC_GITHUB_TOKEN`, keyring `github` entry, CLI `secret github` | `app-sync/src/secrets.rs`, `app-cli`, PRODUCT/AGENTS docs; keyring stays for dormant remote sync |
| Old project/task tests that encode tag matching, the dashboard views or follow-up states | `app-ui/src/shell/tests.rs`, `app-projects/src/lib.rs` |
| Global `collapsed` state file (moves into `.sic/workspace.json`) | `app-ui/src/shell/tree.rs`, `app-ui/src/shell/mod.rs` |
| Stack product line, §7 project/follow-up rows, §8 `octocrab` row, crate-map follow-up note | `stack_revision_2.md`; the new ADR records the removal |

Keep: the Markdown task parser and `set_status`, agenda date groups, calendar, vault
tree, tab model, native folder picker, `git2` snapshot, atomic writes and dirty-buffer
guards.

The task parser keeps recognising the old metadata tokens at the end of a line so a
legacy line still displays a clean title. That is a compatibility shim, not a feature:
remove it when no old task lines remain.

## Migration

- Existing `type: project` notes outside a project folder stay readable as **legacy
  single-note projects**: the title comes from the note, the repo from the first
  `repos:` entry (resolved against the vault root as today), and the tasks are the
  checkboxes in that note. Milestones and owners are no longer rendered.
  A one-line banner says it is a legacy project and points at folder projects.
- Old `project:` tags stop grouping tasks. The files are not rewritten, and the tag is
  still stripped from the title. This is the breaking view change to call out in the
  release note; cross-note project task lists must move their notes into a project
  folder or keep them in the project note.
- New projects use the folder marker. A conversion action for legacy notes ("move this
  note into a new project folder and rewrite tags") is a follow-up only if real vaults
  need it. Do not move user files automatically.
- The SQLite task table drops the unused columns in one migration. The index remains
  disposable; a rebuild from files produces the same result.
- The GitHub token and follow-up states disappear. Old `follow-up:` tokens stay in
  files, are stripped from titles, and are not resolved. The release note says so.

## Release gate

M10 is done for the release when this walkthrough works on a real vault and
`./scripts/check.sh` is green:

1. Create a project; the page opens with New note, New task and a Link repository row.
2. Add a note and a task from the page; both appear without a manual tag.
3. Capture a task from inside the project; it lands in the project's `Inbox.md`, not
   the vault Inbox.
4. Set a due date with `d`; the line changes and Agenda groups it under that date.
5. Clear the due date with `shift-d`; only the token disappears.
6. Toggle a task; it dims in Tasks and leaves Agenda.
7. Link a real repo; branch and dirty count show. Pick a non-git folder; it is refused
   with an inline error and no file change.
8. Move a note from the vault into the project folder with the tree's Move to folder;
   its tasks join the project.
9. Rename the project folder; the project list and tasks follow.
10. Open a legacy `type: project` note; the banner shows and tasks still work.
11. Right-click a folder and choose Use as project; no files move.
12. Quit and reopen; the same tabs and folded folders return, the files are exactly as
    written, and no index is required to read them.

UI evidence is captured under X11 as `docs/archive/spikes/gpui-smoke.md` describes. The release
note carries the breaking changes.

## Proposed task breakdown

Numbers are provisional; cut these files only after the direction is accepted. Each
task is one agent session and one mergeable change.

| Task | Scope | Depends on | Done when |
|---|---|---|---|
| **M10-001 Project folder model** | `app-projects`: discover folders with `_project.md`; parse only `repo:`; load legacy `type: project` notes; create the marker; project list and note counts; nested marker errors; ADR supersedes D-0027 | — | A folder project lists with its notes; legacy notes still list; nested and malformed markers are reported; tests cover discovery, repo parsing, creation, legacy fallback and nesting |
| **M10-002 Project page and folder actions** | Replace the page with header, repo row placeholder, actions, tasks and notes; add Use as project (tree and palette) and Move to folder on the Notes tree; combine the project and task load into one background pass; delete List/Board/Timeline, milestones, owners and commit list; project tab open/close and rename/move remap | 001 | Create a project, add a note and a task from the page, move a note into the folder, and return via Back/Escape without losing the project tab; renaming the open project follows it or closes cleanly; no dead controls; UI evidence recorded |
| **M10-003 Repository link and status** | Single `repo:` picker, preserving frontmatter setter, relative path inside the vault, git status line, change/remove, inline errors, remove commit list | 001, 002 | Link a real repo and see branch/dirty/ahead/behind/last commit; non-git and missing paths show inline; no write on refusal; tests cover no frontmatter, existing key, unknown keys, path quoting and key removal |
| **M10-004 Cut task metadata, follow-ups and GitHub token** | Delete forge, follow-up action/state, `octocrab`/`tokio`, GitHub secret path; remove project/repo/follow-up from index queries and row details; keep parser shim; SQLite migration; ADR supersedes D-0029 and amends D-0014 and D-0032 | 002 | No follow-up action, `octocrab` or GitHub secret remains; old task lines still show clean titles; `cargo tree -p app-git` has no octocrab/tokio; migration test passes; check green |
| **M10-005 Tasks pane, capture and due dates** | Group tasks by project folder, reusing the combined project/task load; source note in rows; capture target follows the project; Set/Clear due date writer with `d`/`shift-d`; palette mirrors; keyboard selection across headers; amend D-0016 | 001, 004 | A task captured in a project appears there and in Tasks; due date set/clear rewrites only its line; proptest proves set-twice is idempotent and clear leaves the line minus the token; closed tasks dim and undo; headers are skipped by arrows; tests cover grouping, precedence, CRLF, stale and dirty; UI evidence recorded |
| **M10-006 Docs, release note and cleanup** | Update PRODUCT, DESIGN, PLAN, AGENTS, stack §7/§8; mark M5-004/M5-005 superseded; delete dead code/tests; write the release note; run full check | all | Docs match the shipped model; no dead project/forge code; `./scripts/check.sh` green; release note lists the breaking changes |
| **M10-007 Workspace state** | `.sic/workspace.json` in `app-runtime`: open tabs, active note and folded folders; atomic save on each change, restore on open, skip missing notes; hidden from the walk, tree and index | — | Reopening a vault returns the same tabs and folds; a malformed file falls back to empty; workspace round-trip tested; no new dependency and no index involvement |

If a task does not fit one session, split it before starting: M10-002 between the page
and the two tree actions, and M10-005 between grouping and the due-date writer. Do not
merge unrelated work to save a task.

## Release note draft

> **Projects are folders now.** A folder with `_project.md` is a project; its notes and
> tasks belong to it, and an optional `repo:` in that note shows branch and status.
> Existing `type: project` notes still open as legacy projects; move the note into its
> own folder to use the folder model. Board, timeline, milestones, owners, project
> status and GitHub follow-ups are removed. Task `project:`, `repo:` and `follow-up:`
> tags no longer group or resolve; they still display a clean title. The Notes tree
> gains Move to folder, and you can set and clear a task's due date from the Tasks pane
> with `d` and `shift-d`.

## Decisions taken (proposed)

| Question | Answer |
|---|---|
| Cut milestones, owners, board, timeline and forge follow-ups? | Yes. They are the confusing layer and none of them creates or edits work. |
| One repository per project? | Yes. Multiple repos can be multiple projects; a `repos:` list can come back if a real need appears. |
| Project status? | Cut. The folder exists or it does not. A status field and a sort order can be added later with an action that edits it. |
| Old `project:` tags? | Stop grouping by them now, keep stripping them from titles, show the legacy banner. A conversion script is an optional follow-up. |
| In-app due date editing? | Yes. `d` / `shift-d` on a task. Without it the emoji syntax stays the only way to set a date, and tasks remain half-usable. |
| Keep Tasks and Agenda separate? | Yes. Tasks by project, Agenda by date. The split is now obvious; merging them would add toggles and filters. |
| Closed tasks in Tasks? | Keep them dimmed under the open rows so a mistaken toggle can be undone without opening the note. Agenda hides them. |
| Refuse a non-git repository pick? | Yes. Write only a folder that resolves to a git repository; show an inline error otherwise. A broken link is worse than a refusal. |
| In-app move? | Add one **Move to folder…** action on tree rows. The folder model is unusable if bringing a note into a project requires the file manager. It reuses the rename path and does not rewrite wikilinks. |
| Legacy conversion action? | Not in this release. Show the banner and manual steps; add a converter only if real vaults need it. |
| Persist workspace state? | Yes, but only as `.sic/workspace.json`: tabs, active note and folded folders, atomic writes, hidden from the walk. No protobuf, no binary state, no database. |

## Open questions

Recommended answers in parentheses; only disagree where it matters.

1. **Is M10 release-blocking?** (Yes. It is the difference between "complete" and "a
   tracker that cannot track." M9 moves after the release.)
2. **Does the project page list notes, or only tasks and the project note?** (List
   them. The folder is the unit; the page should show its files. If a project holds
   thousands of notes, the vault tree remains the complete browser; do not virtualise
   the page in this phase.)

## Not doing (YAGNI)

No issue tracker, sprint board, Gantt, task dependencies, recurring tasks, assignees,
custom statuses, nested projects, multiple repos per project, forge sync, repo source
browsing, project templates, archive workflow, date-picker popover, drag and drop, or
new dependency. No database-required data and no automatic moves during migration; the
user's Move to folder action is explicit. No wikilink rewriting on move or rename.

## Evidence

- Product loop: `docs/PRODUCT.md` lines 24–26.
- Task model and token limits: `docs/decisions/0014-task-model.md`.
- Capture target and format: `docs/decisions/0016-quick-capture.md`.
- Project schema and read-only rule: `docs/decisions/0027-project-frontmatter.md`;
  M5-002 out-of-scope note in `docs/tasks/M5-002-project-view.md`.
- Follow-up automation: `docs/decisions/0029-github-follow-ups.md`;
  `app-git/src/forge.rs`.
- GitHub keyring entry: `docs/decisions/0032-keyring-secrets.md`.
- Task creation and capture: `app-ui/src/shell/projects.rs` (`create_project`),
  `app-ui/src/shell/tasks.rs` (`capture_task`), `app-core/src/task.rs`
  (`append_capture`).
- Tag matching: `app-ui/src/shell/rows.rs` (`task_belongs`).
- Project page rendering: `app-ui/src/shell/projects.rs`.
- Task views and sort: `app-ui/src/shell/rows.rs` (`sort_tasks`, `agenda_groups`),
  `app-ui/src/shell/sidebar.rs` (`task_body`, `project_body`).
- Tree rename and trash path, reused for Move to folder: `app-ui/src/shell/tree.rs`
  (`rename_entry`, `trash_entry`).
- Pane loading and the current index ceiling: `app-ui/src/shell/panes.rs`
  (`load_tasks`, `load_projects`, `load_repos`).
- Not verified by running the app: this diagnosis comes from the code, tests and
  decision records. No screenshots were taken.
