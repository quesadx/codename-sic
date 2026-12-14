# ksic — development plan

Status: preview push ([plans/preview.md](plans/preview.md)) done 2026-12-14 except publishing: M28-002, M29-001…M29-006 and M30-001…M30-004, M30-006, M30-007 done; version 0.1.0-preview; M30-005 waits on the user's go-ahead to tag and publish the GitHub release. M28-001 garden pass done 2026-12-14 (shelved plots, whole nameplates, ctrl-click tabs, selection across reloads); M27-001 calendar release pass done 2026-12-14 (event repeat, reminder, spoken times; D-0054); M26-001 finish pass done 2026-12-14 (find in note, `[[` completion, menu/palette coverage); M16-002 polish round, M16-003 backend hardening and M16-006 RAM diet (`RAM.md`, D-0050) done (rail actions restored, D-0049); student-fit plan ([plans/student-fit.md](plans/student-fit.md)) done through M22 (M18-004/005 and M21-003 landed 2026-12-13); hardening plan ([plans/hardening.md](plans/hardening.md)) done 2026-12-13; M15 overhaul done (M15-001…M15-011; plan in [plans/overhaul.md](plans/overhaul.md); D-0045/D-0047/D-0048 accepted 2026-12-13); M12 course workspace done (M12-001…M12-005, gate met 2026-12-10); M11
markdown-first surfaces done (M11-001…M11-008, gate met 2026-12-10; M11-008 is the
calendar categories and link-picker follow-up); M10
folder projects and tasks done (M10-001…M10-008, gate
met 2026-12-10); M7 editor v1 done (gate met 2026-12-07); M8 tabs and polish done (gate
met 2026-12-09; M8-028/M8-029 followed up on 2026-12-11 with the sidebar's narrow
width, the garden colours, and the Tasks/Calendar row menus and pills; M8-030 then put
every size on one scale, dropped bold chrome and moved separators to ` - `); M9 Live Preview spike passed, the M9-002 platform upgrade and the
M9-003 live editor core landed on 2026-12-10, and M9-004/M9-005/M9-006 closed the
interaction and polish gaps on 2026-12-11; M9-007/M9-008 settled the setup window and
M9-011 made first-run setup one decision on 2026-12-12; M14 garden view done
(M14-001, 2026-12-10); M13 link rewriting done
(M13-001, 2026-12-10); M6 done
(M6-001–M6-006, gate met 2026-11-26), M5 done (M5-001–M5-005, gate met 2026-11-26;
board/timeline and forge follow-ups superseded by M10), M4 done (M4-001–M4-009, gate met
2026-11-25). Projects are registry or `.git` folders with a hub, and events can
link to one vault path (D-0040, D-0046).
Remote sync (WebDAV/Nextcloud, Google Drive and CalDAV) is disabled in the app and
deferred post-v1 (D-0034); its code stays dormant in the workspace. Product:
[PRODUCT.md](PRODUCT.md). Stack: [../stack_revision_2.md](../stack_revision_2.md).
Rules and workflow: [../AGENTS.md](../AGENTS.md).

## How this plan works

One file per task in `docs/tasks/`; the task file is the durable record (goal, scope,
acceptance criteria, verification, dated log, result). `scripts/status.sh` derives the
board from task frontmatter, so nobody hand-maintains a status list. Decisions are one
file each in `docs/decisions/`.

- **Stable here:** phase order, exit gates, task-selection rules, spec map.
- **Mutable in task files:** status, branch, log, result.
- **Never silent:** stack deviations need an ADR and user sign-off.

Task selection: the user names a task, or an agent takes the first `todo` in the current
phase whose `depends_on` are all `done`. Do not start a later phase before the current
phase gate is met, unless a task is explicitly marked as a parallel spike.

Task sizing: one task should fit one agent session and one mergeable change. If it does
not, split it before starting. Tasks are written one phase ahead, not all at once.

## Phases and exit gates

| Phase | Outcome | Exit gate |
|---|---|---|
| **M0 Foundation** | Dev shell, workspace, GPUI proof, quality gates | Window opens on Linux/Wayland; `./scripts/check.sh` green |
| **M1 Headless vault** | Vault I/O, Markdown/frontmatter parse, SQLite+FTS index, CLI | Fixture vault indexed and searchable via `ksic`; index rebuild deterministic |
| **M2 Walking skeleton UI** | App shell, note list, quick switcher, command palette, editor + save | Edit a real vault from the app without data loss |
| **M3 Tasks** | Checkbox parsing, task views, quick capture, VTODO mapping, agenda | Tasks round-trip and appear in the agenda |
| **M4 Calendar** | vdir storage, month/week views, events, reminders, ICS; CalDAV dormant | Two-way sync against local Radicale, then Nextcloud (historical; disabled in v1) |
| **M5 Projects + git** | Project notes/views, git2 status/branches/log, forge follow-ups | A real repo is linked and follow-ups resolve |
| **M6 Sync + OAuth** | RemoteStore/OpenDAL WebDAV + Drive, conflict merge, PKCE loopback, keyring (dormant) | Nextcloud two-way sync verified in M6; disabled in v1 (D-0034) |
| **M7 Editor v1** | Installable build, full-text search, wikilink navigation/backlinks | Install and use the editor daily; search and links work without data loss |
| **M8 Tabs** | Multiple note tabs, replace-active/new-tab flows, dirty prompts | Open, replace and close several notes without losing an edit; check green |
| **M10 Projects as folders** | Folder projects, grouped tasks, due dates, repo link, workspace state | A new user runs the M10 release walkthrough without hand-editing metadata; check green |
| **M11 Markdown-first surfaces** | One Tasks pane with By project / By due, project work surface, Calendar Day list with open due tasks, multi-day spans | The surface rule holds; groupings survive restart; the project page and Day list pass their checks; check green |
| **M12 Course workspace** | Events link to one vault path, project pages list their events, repositories are a path and Open | A semester folder with two course projects links an event to one course; the Day list and course page both show it; check green |
| **M14 Garden** | A notes-and-references garden tab: plants on folder beds, leaves from incoming links, roots to neighbours | 0, 1 and 1,000 notes open without lag; broken and self links add no leaves; check green |
| **M15 Overhaul** | One tab-based navigation model, projects from a registry and `.git` with a real hub, friendlier task and event input, `.ksic/` storage | A new user lands on Home, captures a task and an event from one prompt, opens a project hub, and sees no `calendar/`, `.ksic/` or ksic marker file; a repo stays `git status` clean; check green |
| **M9 Live Preview** | Spike-gated zorite + gpui-kit 0.13 migration, true Live Preview in the tabs (post-release) | 100 KB typing, reveal-on-caret and save/undo/tab safety pass the spike gate |

Releases: **v0.1** = M0–M2, **v0.2** = M3–M4, **v0.3** = M5 (projects and git),
**v1.0** = M7 + M10 + M11 + M12 (editor, folder projects, grouped tasks, one task pane,
shared date axis and course workspace). M8 (tabs) is post-v1; M9 (Live Preview) is
post-release and conditional on its spike. M6 remote sync stays dormant until after v1.
Exports, updater and non-editor packaging move to a post-v1 backlog.

## M0 — Foundation

Gate: **met on 2026-11-25.** A GPUI window opens on this Linux/Wayland machine and the
full check passes. Evidence: `docs/spikes/gpui-smoke.md`, D-0001–D-0004.

| Task | Title |
|---|---|
| [M0-001](tasks/M0-001-dev-shell.md) | Dev shell and repo hygiene |
| [M0-002](tasks/M0-002-gpui-smoke.md) | GPUI smoke window |
| [M0-003](tasks/M0-003-workspace.md) | Workspace skeleton |
| [M0-004](tasks/M0-004-quality-gates.md) | Quality gates and CI |

M0-002 is the risk gate. If the pinned GPUI route fails, record findings and a proposed
ADR before changing the stack; M1 does not depend on GPUI and can proceed regardless.

## M1 — Headless vault

Gate: **met on 2026-11-25.** A fixture vault is indexed and searchable via `ksic`, and
the index rebuild is deterministic.

| Task | Title |
|---|---|
| [M1-001](tasks/M1-001-runtime.md) | Runtime foundation |
| [M1-002](tasks/M1-002-vault-io.md) | Vault discovery and safe note I/O |
| [M1-003](tasks/M1-003-markdown.md) | Markdown and frontmatter parsing |
| [M1-004](tasks/M1-004-index.md) | SQLite index and FTS5 |
| [M1-005](tasks/M1-005-watcher.md) | Incremental indexing and file watching |
| [M1-006](tasks/M1-006-cli.md) | CLI vault and search commands |

M2 task files are cut when M1 is close to its gate.

## M2 — Walking skeleton UI

Gate: **met on 2026-11-25.** A real fixture vault was edited and saved without data
loss, preview works, and editable vault/theme/keymap defaults load before the window.
Evidence: M2-005/M2-007/M2-008 task logs and D-0013.

| Task | Title |
|---|---|
| [M2-001](tasks/M2-001-shell-theme.md) | App shell and theme |
| [M2-002](tasks/M2-002-vault-notes.md) | Vault open and note list |
| [M2-003](tasks/M2-003-palette.md) | Quick switcher and command palette |
| [M2-004](tasks/M2-004-note-view.md) | Read-only note view |
| [M2-005](tasks/M2-005-editor-save.md) | Editor, dirty state and atomic save |
| [M2-006](tasks/M2-006-live-preview-spike.md) | Live-preview editor spike |
| [M2-007](tasks/M2-007-live-preview.md) | Live-preview integration |
| [M2-008](tasks/M2-008-settings-keymap.md) | Minimal JSONC settings and keymap |

M2-006 is the preview risk gate: it may end in a no-go and name the fallback for M2-007.
M2-008 depends on the palette and editor actions being real.
M3 task files are cut as M3 approaches its gate; M3-001 is the task parser/index work
named by M2-008.

## M3 — Tasks

Gate: **met on 2026-11-25.** Tasks round-trip through atomic writes, quick capture
appends to `Inbox.md`, and open tasks appear in the agenda grouped by due date.
Evidence: M3-003/M3-004/M3-005 task logs and D-0014–D-0017.

| Task | Title |
|---|---|
| [M3-001](tasks/M3-001-task-parser.md) | Markdown task parser and index |
| [M3-002](tasks/M3-002-task-view.md) | Task list view |
| [M3-003](tasks/M3-003-toggle-task.md) | Toggle task completion |
| [M3-004](tasks/M3-004-quick-capture.md) | Quick capture a task |
| [M3-005](tasks/M3-005-agenda.md) | Task agenda |

M3-001 covers checkbox parsing and indexing only. M3-002 exposes those tasks in a readable
sidebar view. M3-003 round-trips the checkbox through an atomic write. M3-004 appends a
captured task to `Inbox.md`. M3-005 groups open tasks by due date in the agenda. VTODO
mapping needed the `calcard`/`app-calendar` boundary that M4 introduces, so it followed the
calendar work and shipped as M4-002 rather than blocking the M3 gate.

## M4 — Calendar

M4-001 through M4-009 done. Gate: **met on 2026-11-25.** Two-way sync was verified
against local Radicale and a Docker Nextcloud instance. CalDAV sync is disabled in the
app since D-0034; the vdir store, local calendar, ICS import/export and VTODO mapping
remain.

| Task | Title |
|---|---|
| [M4-001](tasks/M4-001-calendar-model.md) | Calendar event model and iCalendar round-trip |
| [M4-002](tasks/M4-002-vtodo-mapping.md) | VTODO model and Markdown task mapping |
| [M4-003](tasks/M4-003-vdir-store.md) | vdir calendar store |
| [M4-004](tasks/M4-004-calendar-views.md) | Calendar month and week views |
| [M4-005](tasks/M4-005-event-editor.md) | Calendar event editor |
| [M4-006](tasks/M4-006-reminders.md) | Event reminders while the app runs |
| [M4-007](tasks/M4-007-ics-import-export.md) | ICS import and export |
| [M4-008](tasks/M4-008-caldav-sync.md) | CalDAV two-way sync |
| [M4-009](tasks/M4-009-nextcloud-discovery.md) | Nextcloud verification and collection discovery |

M4-008 syncs the vdir collection against a standard CalDAV server; Radicale is the first
verified server. M4-009 adds well-known/principal/home-set discovery and verifies Nextcloud.
M4-001 is the `calcard`/`jiff` boundary those tasks build on; M4-002 adds tasks to the same
model; M4-003 adds the local file store; M4-005 adds targeted event writes.

## M5 — Projects and git

Gate: **met on 2026-11-26.** A real repository is linked in a project dashboard and
GitHub follow-ups resolve, completing closed tasks. Evidence: M5-003/M5-005 task logs,
D-0028/D-0029.

| Task | Title |
|---|---|
| [M5-001](tasks/M5-001-project-model.md) | Project model and index |
| [M5-002](tasks/M5-002-project-view.md) | Projects pane and project detail |
| [M5-003](tasks/M5-003-local-git.md) | Repo linking and local git status |
| [M5-004](tasks/M5-004-project-board.md) | Project board and timeline views |
| [M5-005](tasks/M5-005-forge-follow-ups.md) | Forge follow-up resolution |

M5-001 parses project frontmatter and exposes project notes; M5-002 renders the pane and
dashboard; M5-003 adds `app-git` and linked-repo snapshots; M5-004 adds the board and
timeline views; M5-005 adds the `Forge` trait, GitHub resolution and automatic completion
of closed follow-ups. Local git is read-only in M5; fetch/pull/push stay with the system
CLI, and forge writes are out of scope.

## M6 — Sync and OAuth (dormant)

Gate: **met on 2026-11-26.** Nextcloud two-way sync; conflicts handled without data
loss. Evidence: M6-003 task log and screenshots. M6-005 adds the Google Drive backend
behind the same boundary; a real Google run remains blocked by app credentials and
scope verification (D-0033). Remote sync is disabled in the app since D-0034: the
crates and tests stay, but settings and UI entry points are gone.

| Task | Title |
|---|---|
| [M6-001](tasks/M6-001-remote-store.md) | RemoteStore and WebDAV backend |
| [M6-002](tasks/M6-002-vault-sync.md) | Three-way vault sync and conflicts |
| [M6-003](tasks/M6-003-sync-ui.md) | Sync settings, action and Nextcloud gate |
| [M6-004](tasks/M6-004-keyring.md) | OS keyring for secrets |
| [M6-005](tasks/M6-005-oauth-drive.md) | PKCE loopback OAuth and Google Drive |
| [M6-006](tasks/M6-006-audit-fixes.md) | Codebase audit fixes |

M6-001 adds `app-sync`, the blocking `RemoteStore` boundary and OpenDAL's exact-pinned
WebDAV service over reqwest with rustls and ring. M6-002 adds the stateful three-way
vault sync, SQLite sync state and conflict copies. M6-003 wires settings and the sync
action, then verifies the gate against a real Nextcloud. M6-004 moves the CalDAV,
WebDAV and GitHub secrets into the OS keyring with an environment fallback. M6-005 adds
a minimal PKCE loopback flow behind `OAuthProvider` and the Google Drive backend; real
Google verification depends on app credentials, so Nextcloud remains the gate.

## M7 — Editor v1

Gate: **met on 2026-12-07.** A built app opens the vault, full-text search opens a note
at its match, and wikilinks/backlinks navigate without data loss. No new integration
work. Evidence: M7-001, M7-002 and M7-003 task logs.

| Task | Title |
|---|---|
| [M7-001](tasks/M7-001-installable-build.md) | Installable editor build |
| [M7-002](tasks/M7-002-fulltext-search.md) | Full-text search pane |
| [M7-003](tasks/M7-003-wikilinks-backlinks.md) | Wikilink navigation and backlinks |

The editor itself shipped in M2: raw editing, atomic save, external-change refusal,
fuzzy quick switcher, command palette and the `f5` preview toggle. M7 makes it a daily
driver instead of adding tabs, plugins or a second rendering engine. Projects are
rebuilt as folders by M10 before the first release (D-0036); the old board, timeline,
milestones and forge follow-ups are gone (D-0037). Remote sync (CalDAV,
WebDAV/Nextcloud, Google Drive) is disabled and deferred (D-0034).

Deferred until after v1.0: remote sync (WebDAV/Nextcloud, Google Drive, CalDAV),
HTML/ICS/CSV export, Typst PDF, DOCX, updater, AppImage and platform installers,
accessibility/performance hardening, splits and a graph view. Tabs are M8 (post-v1);
true Live Preview is M9, post-release and spike-gated.

## M8 — Tabs (post-v1)

Gate: **met on 2026-12-09 (M8-001…M8-016 done).** Several notes open in tabs, replace
and new-tab flows, dirty close/quit dialogs, and a safe quit; `./scripts/check.sh`
green. No tab persistence, drag-reorder or splits.

| Task | Title |
|---|---|
| [M8-001](tasks/M8-001-note-tabs.md) | Note tabs and replace flow |
| [M8-002](tasks/M8-002-tab-safety.md) | Tab close, quit and reload safety |
| [M8-003](tasks/M8-003-ui-polish.md) | UI polish pass |
| [M8-004](tasks/M8-004-ui-modules.md) | Modular shell and chrome polish |
| [M8-005](tasks/M8-005-ui-hardening.md) | Hardening pass over the recent UI changes |
| [M8-006](tasks/M8-006-ui-flow.md) | UI flow completion |
| [M8-007](tasks/M8-007-vault-flow.md) | Vault tree, syntax highlighting and view tabs |
| [M8-008](tasks/M8-008-open-path-perf.md) | Open-path and index performance |
| [M8-009](tasks/M8-009-tree-virtualization.md) | Virtualized vault tree |
| [M8-010](tasks/M8-010-pane-rail.md) | Window-edge pane rail |
| [M8-011](tasks/M8-011-vault-picker.md) | Vault folder picker |
| [M8-012](tasks/M8-012-first-run-layout.md) | First-run layout |
| [M8-013](tasks/M8-013-theme-toggle.md) | Theme toggle |
| [M8-014](tasks/M8-014-snappy-interactions.md) | Snappy interactions |
| [M8-028](tasks/M8-028-sidebar-and-garden-polish.md) | Sidebar narrow width and garden polish |
| [M8-029](tasks/M8-029-tasks-calendar-polish.md) | Tasks and calendar surface polish |
| [M8-030](tasks/M8-030-size-scale.md) | One size scale, no bold chrome, hyphen separators |

M8-001 ships the tab model, the built-in `TabBar` strip and the open flow. A plain open
replaces the active tab's file when it is clean; an already-open note activates its tab;
a dirty replace asks Save / Discard / Cancel. Ctrl-click on a note row or
`ctrl-shift-enter` opens a new tab; a new note always opens one. Each tab keeps its own
editor, undo, caret, dirty state and reading mode. M8-001 also ships the safety floor:
a dirty close asks before dropping a buffer, and background task/capture writes refuse
the tab for that path. M8-002 adds the full close/quit/reload UX and tests: Save /
Discard / Cancel dialogs for a dirty close and quit, save-all on quit, no dirty-tab
reload refusal, and late-load guards. M8-003 completed an
orthogonal polish pass over `app-ui`; it did not change tab ownership or the M8 gate.
M8-004 split the shell into region modules and added the hideable/movable chrome panels,
removed the on-screen shortcut hints and the note header, and added right-click menus;
it also did not change tab ownership. M8-005 hardened those changes without touching the
look: shared dispatch/render paths, stale-result guards and small correctness fixes.
M8-006 made every view reachable and complete: the calendar is a sixth pane with a
day list and a New event path, pane switches own the content surface, the palette covers
all panes, and errors retry. M8-007 makes the vault a folder tree with create, rename
and trash actions, highlights Markdown in the editor, and keeps the calendar and project
surfaces as tabs beside notes. M9 follows M10, M11 and the first release; the editor swap
depends on M8's tab model.

## M10 — Projects as folders (release)

Gate: **met on 2026-12-10.** A new user can create a project, add a note and a task
from its page, capture into the project's `Inbox.md`, set and clear a due date, toggle a
task, link a repository, move and rename the folder, and open a legacy project note
without hand-editing metadata. `./scripts/check.sh` is green. Evidence: task logs
M10-001…M10-008 and the X11 screenshots recorded there.

| Task | Title |
|---|---|
| [M10-001](tasks/M10-001-project-folders.md) | Project folder model |
| [M10-002a](tasks/M10-002a-project-page.md) | Project page for folder and legacy projects |
| [M10-002b](tasks/M10-002b-folder-actions.md) | Use as project and Move to folder |
| [M10-003](tasks/M10-003-repository-link.md) | Repository link and status |
| [M10-004](tasks/M10-004-cut-metadata.md) | Cut task metadata, follow-ups and GitHub token |
| [M10-005](tasks/M10-005-tasks-pane.md) | Tasks pane, capture and due dates |
| [M10-006](tasks/M10-006-docs-release.md) | Docs, release note and cleanup |
| [M10-007](tasks/M10-007-workspace-state.md) | Workspace state |
| [M10-008](tasks/M10-008-hardening.md) | Hardening pass over the M10 changes |

A project is a vault folder containing `_project.md`; the folder is the identity, the
folder name is the title, and every note under it belongs to the project. The marker
reads one optional `repo:` and the page shows the folder's upcoming linked events, open
tasks and the repository path with Open. The task `project:`, `repo:` and `follow-up:`
metadata, board, timeline, milestones, owners, forge follow-ups and GitHub token are
removed (D-0036, D-0037);
legacy `type: project` notes stay readable (M11 removes that path). The Tasks pane groups
by project and edits due dates; capture names its target. `.ksic/workspace.json` carries
tabs, the active note and folded folders. The full direction and release walkthrough live
in [plans/tasks-projects.md](plans/tasks-projects.md).

## M11 — Markdown-first surfaces (release)

Gate: **met on 2026-12-10.** One Tasks pane with By project / By due; the project page is
the folder's work surface; the Calendar Day list shows events and open due tasks;
selecting a lens never changes the open calendar/project content; multi-day events render
on every covered day and PRODUCT stops claiming recurrence. `./scripts/check.sh` is green.
Evidence: task logs M11-001…M11-006, their app-ui tests and the X11 screenshots recorded
in M11-006. The detailed plan is
[plans/markdown-first.md](plans/markdown-first.md).

| Task | Title |
|---|---|
| [M11-001](tasks/M11-001-surface-rule.md) | Surface rule and one Tasks pane |
| [M11-002](tasks/M11-002-project-diet.md) | Project diet, one identity and the work surface |
| [M11-003](tasks/M11-003-calendar-day-list.md) | Calendar Day list with due tasks and month dots |
| [M11-004](tasks/M11-004-multi-day-spans.md) | Multi-day event spans |
| [M11-005](tasks/M11-005-claims-copy.md) | Claims copy and the event editor's series line |
| [M11-006](tasks/M11-006-hardening.md) | Hardening pass over M11 |
| [M11-007](tasks/M11-007-hardening-followup.md) | Hardening follow-up over the M11 surfaces |
| [M11-008](tasks/M11-008-calendar-polish.md) | Calendar event categories and link picker |

M11-008 delivers the deferred event categories with their filter consumer, and replaces
the typed event Link with the grouped picker; D-0043 records both. The M11 gate stays met.

## M12 — Course workspace

Gate: **met on 2026-12-10.** An event links to one vault path. A semester is a plain
folder and a course is a project folder inside it; no semester entity and no nested
projects. The Calendar Day list shows the link chip, the project page lists the project's
upcoming events and pre-fills New event, and the repository row is path plus Open.
Evidence: M12-001/M12-002 logs, their app-ui tests, the X11 screenshots under
`/tmp/opencode/` and `./scripts/check.sh`.

| Task | Title |
|---|---|
| [M12-001](tasks/M12-001-event-links.md) | Event link model and Day list link |
| [M12-002](tasks/M12-002-project-page-events.md) | Project page events and a link-only repository row |
| [M12-003](tasks/M12-003-docs.md) | Course workspace docs and the repository decision |
| [M12-004](tasks/M12-004-hardening.md) | Hardening pass over the M12 changes |
| [M12-005](tasks/M12-005-release-cut.md) | Release cuts name the course workspace |

D-0040 records the one-link event model; D-0041 records the link-only repository row.
M12-003 updates PRODUCT, README and this plan. M12-004 audits the series and closes the
link navigation and validation edges; the gate stays met.

## M13 — Link integrity

Done 2026-12-10 (M13-001). Renaming or moving a note or folder rewrites the wikilinks
and local Markdown links that pointed at it (D-0042). No new entity or link table: one
pass over the vault's note bytes; affected dirty buffers refuse the change. Event link
paths remain as D-0040 describes.

| Task | Title |
|---|---|
| [M13-001](tasks/M13-001-rename-rewrites-links.md) | Rewrite note links on rename and move |

## M14 — Garden

Done 2026-12-10 (M14-001). One plant per note on a folder bed; leaves count resolved
incoming links, the stem scales with note length, and the colour fades to gray over 30
days. Hover or keyboard focus draws roots to connected plants, click/Enter opens the
note, and the status line carries name, references and last edit. Reuses the index
(M1), resolved links (M7/M13), the dashboard tab and the theme.

| Task | Title |
|---|---|
| [M14-001](tasks/M14-001-garden-view.md) | Garden view |

## M15 — Overhaul

Gate: **met on 2026-12-12 (M15-001…M15-011 done).** The sidebar navigates and the main area shows: everything in the main area
is a tab (D-0045). A project is a registry entry or a `.git` folder with a hub, and ksic
writes no marker in project folders (D-0046). Tasks and events share one input, date
picker and row (D-0047). Everything ksic remembers lives in `.ksic/`, and capture routes
to the active note, then the inbox (D-0048). D-0045 to D-0048 are `accepted` (D-0045, D-0047 and D-0048 on 2026-12-13). Evidence per task: its log and X11 screenshots; the
gate walkthrough is in [plans/overhaul.md](plans/overhaul.md) and M15-011.

| Task | Title |
|---|---|
| [M15-001](tasks/M15-001-plumbing-hidden.md) | Plumbing hidden |
| [M15-002](tasks/M15-002-ksic-storage.md) | .ksic storage and the inbox setting |
| [M15-003](tasks/M15-003-tab-enum.md) | One Tab enum |
| [M15-004](tasks/M15-004-tasks-view.md) | Tasks view in the main area |
| [M15-005](tasks/M15-005-task-input.md) | Task input, date picker and capture routing |
| [M15-006](tasks/M15-006-calendar-tab.md) | Calendar tab with the Day panel |
| [M15-007](tasks/M15-007-projects-registry-hub.md) | Projects registry, view and hub |
| [M15-008](tasks/M15-008-hub-repo-status.md) | Repo status in the hub |
| [M15-009](tasks/M15-009-home-panel-rail.md) | Home tab, right panel and five-cell rail |
| [M15-010](tasks/M15-010-events-from-prompt.md) | Events from the capture prompt |
| [M15-011](tasks/M15-011-docs-hardening.md) | Docs and hardening |

Each of 004, 006 and 007 removes one sidebar pane so every merge leaves the app coherent;
008 is isolated behind 007; 009 lands last because it needs every view to exist. D-0046
amends D-0041 (repository state returns, read-only). DESIGN, PRODUCT and README describe the overhauled app (M15-011).

## M16–M22 — Student fit

Gate: **met 2026-12-13.** Plan and rationale in
[plans/student-fit.md](plans/student-fit.md); follow-up fixes in
[plans/hardening.md](plans/hardening.md). M17 is M16-001 (external changes). M18-003
(drag to move) was cut by design.

| Task | Title |
|---|---|
| [M16-001](tasks/M16-001-external-changes.md) | Pick up notes created outside the app |
| [M16-002](tasks/M16-002-polish-hardening.md) | Polish and hardening round |
| [M16-003](tasks/M16-003-backend-hardening.md) | Backend hardening |
| [M16-004](tasks/M16-004-calendar-ux-polish.md) | Calendar always shows the grid; cross-app UX polish |
| [M16-005](tasks/M16-005-ux-consistency.md) | UX consistency pass over labels and rows |
| [M16-006](tasks/M16-006-ram-diet.md) | RAM diet |
| [M18-001](tasks/M18-001-expand-recurrence.md) | Expand recurring events for display |
| [M18-002](tasks/M18-002-weekly-timetable-line.md) | Weekly timetable from the capture prompt |
| [M18-004](tasks/M18-004-skip-occurrence.md) | Skip this occurrence of a series |
| [M18-005](tasks/M18-005-recurring-reminders.md) | Reminders for every occurrence |
| [M19-001](tasks/M19-001-event-links-follow-renames.md) | Event links follow renames and moves |
| [M19-002](tasks/M19-002-note-events.md) | A note shows its events |
| [M20-001](tasks/M20-001-repos-root.md) | Repositories folder and repo picker |
| [M20-002](tasks/M20-002-new-course.md) | New course in one line |
| [M21-001](tasks/M21-001-daily-note.md) | Daily note |
| [M21-002](tasks/M21-002-templates.md) | Notes from templates |
| [M21-003](tasks/M21-003-image-paste.md) | Paste an image into a note |
| [M22-001](tasks/M22-001-gate-dormant-sync.md) | Gate dormant remote code behind features |
| [M22-002](tasks/M22-002-docs.md) | Student positioning and stale pane docs |
| [M22-003](tasks/M22-003-view-state-consistency.md) | View-tab loading, empty and error states |
| [M22-004](tasks/M22-004-page-consistency-pass.md) | Page consistency pass and event end time |
| [M22-005](tasks/M22-005-hub-and-home-polish.md) | Hub section labels and Home first step |
| [M22-006](tasks/M22-006-retry-and-state-standard.md) | Retry on every load error and a documented state standard |
| [M24-002](tasks/M24-002-splitter-keys.md) | Sidebar splitter by keyboard |

## M26 — Finish pass

Done 2026-12-14 (M26-001). A whole-app UI walk: find in note, `[[` completion, a
pointer path for every keyboard entry point and a palette entry for every menu action,
a transient menu strip, and one Today set across Home and Tasks.

| Task | Title |
|---|---|
| [M26-001](tasks/M26-001-find-and-consistency.md) | Find in note, [[ completion and a UI consistency pass |

## M27 — Calendar release pass

Done 2026-12-14 (M27-001). The event form sets repeat and reminder, reads spoken times
and clears an end (D-0054).

| Task | Title |
|---|---|
| [M27-001](tasks/M27-001-event-form-repeat-reminder.md) | Event form repeat, reminder and forgiving times |

## M28 — Garden pass

Started 2026-12-14 (M28-001). The Garden fills the pane: small beds share a shelf,
nameplates name a note whole, ctrl-click opens a new tab and a reload keeps the
selection. M28-002 is a Backlinks refresh observation from the same walk.

| Task | Title |
|---|---|
| [M28-001](tasks/M28-001-garden-polish.md) | Garden layout and interaction polish |
| [M28-002](tasks/M28-002-backlinks-refresh.md) | Backlinks panel refresh after a cold-start note |

## M29 — Release completeness

Gate: every task below done and `./scripts/check.sh` green. A whole-app audit on
2026-12-14 (notes, tasks, calendar, shell) found the data risks, dead ends and day-one
gaps these tasks close; the garden is out of scope. The tasks touch separate areas and
run in parallel worktrees.

| Task | Title |
|---|---|
| [M29-001](tasks/M29-001-calendar-safety.md) | Calendar data safety and copy |
| [M29-002](tasks/M29-002-calendar-zones-fields.md) | Calendar time zones, location and notes |
| [M29-003](tasks/M29-003-tasks-correctness.md) | Task dates, capture grammar and task keyboard paths |
| [M29-004](tasks/M29-004-notes-safety.md) | Notes safety, links and live editor dead ends |
| [M29-005](tasks/M29-005-shell-settings.md) | Settings, window and app basics |
| [M29-006](tasks/M29-006-shell-remaining.md) | Palette key hints, window size, full screen and settings warnings |

## M30 — Preview release

Gate: the preview bar in [plans/preview.md](plans/preview.md) holds: no data loss, no
dead ends, a clean first run, Nix install from a clean clone, honest README and release
note, check green with a recorded Xephyr walk. Met 2026-12-14 except the publish step of
M30-005, which needs the user's go-ahead.

| Task | Title |
|---|---|
| [M30-001](tasks/M30-001-clean-vault-walk.md) | Clean-vault walk |
| [M30-002](tasks/M30-002-crash-safety.md) | Crash and data-safety pass |
| [M30-003](tasks/M30-003-odd-vaults.md) | Large and odd vaults |
| [M30-004](tasks/M30-004-nix-install.md) | Nix install check |
| [M30-005](tasks/M30-005-public-release.md) | Public preview release |
| [M30-006](tasks/M30-006-logic-audit-fixes.md) | Calendar, tasks and projects logic fixes from the preview audit |
| [M30-007](tasks/M30-007-palette-delete-alias.md) | Palette finds trash commands by "delete" |

## M9 — Live Preview (post-release, spike-gated)

Gate: **M9-001 go; M9-002 platform upgrade, M9-003 live editor core, M9-004
interactions, M9-005 polish, M9-006 padding, M9-007/M9-008 setup window, M9-009
narrow-sidebar polish, M9-010 tasks/calendar state polish and M9-011 one-decision
setup done on 2026-12-12.** True
Obsidian-style Live Preview in the note tabs, with rendered Markdown while typing and
source revealed under the caret. M10 and M11 land before the first release, so M9 does
not gate it.

| Task | Title |
|---|---|
| [M9-001](tasks/M9-001-live-preview-spike.md) | Live Preview stack and editor spike |
| [M9-002](tasks/M9-002-gpui-kit-upgrade.md) | gpui-kit 0.13 and Rust 1.100 upgrade |
| [M9-003](tasks/M9-003-live-editor-core.md) | Live editor core |
| [M9-004](tasks/M9-004-live-editor-interactions.md) | Live editor interactions and hardening |
| [M9-005](tasks/M9-005-live-preview-polish.md) | Live Preview polish — caret reveal and readable width |
| [M9-006](tasks/M9-006-readable-padding.md) | Trim readable-width side padding |
| [M9-007](tasks/M9-007-setup-window-polish.md) | Setup window logo, layout and fixed size |
| [M9-008](tasks/M9-008-setup-window-resize.md) | Setup window resize and layout polish |
| [M9-009](tasks/M9-009-sidebar-polish.md) | Narrow sidebar row and calendar header polish |
| [M9-010](tasks/M9-010-tasks-calendar-polish.md) | Tasks and calendar state polish |
| [M9-011](tasks/M9-011-setup-one-decision.md) | Setup screen as one decision |

M9-001 is the parallel spike. The stack evidence: `zorite-editor 0.11.13` needs
`gpui-pre ^0.3.16`; `gpui-kit 0.13.0` pins `gpui-pre =0.3.16` and needs Rust 1.100;
ksic now builds on Rust 1.100.0, `gpui-kit 0.13.0` and `gpui-pre 0.3.16` (M9-002).
D-0035 records the accepted path and the go/no-go gates (app build, 100 KB typing p95
under 50 ms, reveal-on-caret, scroll, undo, save/conflict, IME and accessibility). On a go, M9-002
lands the upgrade, M9-003 replaces the note editor with zorite while keeping the save
and tab contracts, and M9-004 routes links and hardens scroll, keybindings and
accessibility. M9-005 reveals formatting markers on caret and adds the persisted
readable-width option. On a no-go, D-0035 is rejected, D-0012 stays, and the read-only
preview is the fallback.

## Spec map

Read only what the task needs.

| Topic | Section |
|---|---|
| Hardening rules | [§1](../stack_revision_2.md) |
| Language and toolchain | §2 |
| UI layer / GPUI route | §3 |
| Markdown and editing | §4 |
| Storage, index, search | §5 |
| Calendar and time | §6 |
| Tasks and projects | §7 |
| Git and developer integration | §8 |
| Cloud sync and OAuth | §9 |
| Export and import | §10 |
| Extensibility | §11 |
| Build, test, release | §12 |
| Workspace layout | §13 |
| Risks and spikes | §14 |
