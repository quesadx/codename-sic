# ksic — plan

## Where we are

**0.1.4-preview is released** ([M57-001](tasks/M57-001-release-0.1.4.md)): 375 themes and
the instant picker, 61 ms to first frame, 9.9 MB idle (PERFORMANCE.md Run 22, RAM.md). Ships
as a Nix build and a Flatpak ([M46-001](tasks/M46-001-release-packaging.md)).

ksic is notes, a plain `.ics` calendar whose events link to notes, the Garden, drawings,
math and a native PDF viewer (projects, tasks and capture were cut, D-0064). Tabs split
and tear off into windows (M48, M50). Per-phase detail is in the History table and each
task file.

**The web build is a demo** (M34-001 to M34-004, M34-008 done): the same app in the browser,
compiled to WebAssembly, on the sample vault in memory. Nextcloud is not planned
([D-0072](decisions/0072-nextcloud-not-planned.md)); a later "connect to a remote vault"
with options is wanted but undecided. M34-005 to M34-007 are shelved; the WIP is on
`task/M34-005-web-webdav-vault` in its own worktree. All remote sync stays dormant (D-0034).

`./scripts/status.sh` is the live board; this file holds only what it cannot.

## Next

**Campaign, first: ultra performance, part by part** (the user's priority, 2026-12-19).
The focus is three headline claims, each earned by a measured head-to-head win: **the
fastest to open, the lightest on RAM, the lightest on CPU**. Every surface gets a measured
before and after, a budget set by the best competitor, and a follow-up task for what is
left. Nothing else starts until M61-001 to M61-011 and M61-013 are done or blocked;
M61-012 then locks the numbers in. Gate: every surface has a budget and a run, and the
three claims are proven or dropped.

**Ultra rule.** No task stops at micro-tuning. If a budget cannot be met inside the current
stack, the task measures a prototype and writes a `proposed` decision record (a stack change
needs the user's sign-off) instead of closing, and lists every idea tried and rejected with
its number. Start time and CPU budgets are set by M59-001 as "beat the best competitor", and
each of those tasks is held to the same rule.

The three headline tasks come first, right after the harness:

1. [M59-001](tasks/M59-001-head-to-head-performance.md) — the harness and the head-to-head
   numbers that set the budgets (do this first; it also sets the claims rule).
2. [M61-001](tasks/M61-001-cold-start-and-idle.md) — cold start, idle, install size.
3. [M61-009](tasks/M61-009-memory-and-gpu.md) — memory and GPU per surface. **RAM goal:
   idle `RssAnon` 6.0 MB (stretch 4.0) from 9.8, total resident 60 MB (stretch 40) from 83,
   a 1 MB note +20 MB (stretch +12) from +51.**
4. [M61-013](tasks/M61-013-cpu-per-interaction.md) — CPU time and wake-ups while in use.

Then the surfaces, in any order:

5. [M61-002](tasks/M61-002-editor-speed.md) — editor: open, typing, scroll, Live Preview, find.
6. [M61-003](tasks/M61-003-vault-index-search.md) — vault open, index and search at 5,000 and 50,000 notes.
7. [M61-004](tasks/M61-004-tree-tabs-split.md) — sidebar tree, tabs, split panes and windows (includes M50-002).
8. [M61-005](tasks/M61-005-calendar-speed.md) — calendar grids, recurrence, ICS, reminders.
9. [M61-006](tasks/M61-006-garden-speed.md) — Garden (takes over M37-011 and M37-013).
10. [M61-007](tasks/M61-007-drawing-speed.md) — drawings: big boards, editing, export.
11. [M61-008](tasks/M61-008-pdf-speed.md) — PDF viewer.
12. [M61-010](tasks/M61-010-remaining-surfaces.md) — Home, math, dialogs, settings, themes.
13. [M61-011](tasks/M61-011-web-size-and-load.md) — web build size and first load.
14. [M61-012](tasks/M61-012-budgets-and-regression-gate.md) — budgets and a regression gate.

Then, in this order:

1. [M59-002](tasks/M59-002-mcp-server.md) — `ksic mcp`, the vault as a local MCP server (ADR first).
2. [M59-003](tasks/M59-003-garden-export-recap.md) — export the Garden as an image, and a semester recap.
3. [M59-004](tasks/M59-004-pdf-quote-to-note.md) — PDF text selection and quote to note.
4. [M60-001](tasks/M60-001-windows-build.md) — Windows build.
5. [M60-002](tasks/M60-002-macos-build.md) — macOS build.

Open tasks not chosen (kept as `todo`, no order): [M30-009](tasks/M30-009-audit-follow-ups.md),
[M38-001](tasks/M38-001-flatpak-test-build.md) (the Flatpak already ships; close it).
[M37-011](tasks/M37-011-garden-canvas-view.md), [M37-013](tasks/M37-013-garden-arrange-relayout.md)
and [M50-002](tasks/M50-002-split-tearoff-swap-motion.md) move into M61-006 and M61-004.

Backlog, unscheduled (each needs a task file before work starts):

- Edit one occurrence of a repeating event; edit a series with moved occurrences.
- A time-zone picker for new events.
- Screen-reader text for the editors.
- Exports (HTML, PDF, DOCX, CSV), an updater, AppImage and platform installers.
- Connect the web build to a remote vault, with options; and sync: backend undecided, no
  sync planned (needs a decision record). Shelved: [M34-006](tasks/M34-006-ksic-serve.md) and
  [M34-007](tasks/M34-007-desktop-nextcloud-sync.md). Google Drive and CalDAV: post-v1, decide keep or delete.
- Markdown span highlighter instead of syntect:
  [proposal](archive/spikes/markdown-highlighter.md) (needs an ADR).

## How work is done

- **One task, one file** in `docs/tasks/`, copied from
  [000-template.md](tasks/000-template.md). Frontmatter (`id`, `title`, `phase`,
  `status: todo|doing|blocked|done`, `depends_on`, `branch`) drives
  `./scripts/status.sh`; the body holds goal, scope, acceptance, verification, dated log
  and result.
- **Picking.** The user names a task, or take the lowest `todo` whose `depends_on` are
  `done`. A task fits one session and one mergeable change; split it before starting if
  not.
- **New phase.** When "Next" is empty, write the next batch of task files and list them
  here. A phase is a group of related tasks with a one-line gate; it gets one row in the
  history when done.
- **Decisions** are one file each in [decisions/](decisions/README.md). A stack change
  needs a `proposed` ADR and the user's sign-off first.
- **Bigger plans** that span several tasks may get a file while they run; it moves to
  `archive/plans/` when done.

## History

Every phase below is done. The task files are the evidence.

| Phase | Outcome | Done |
|---|---|---|
| M0 | Dev shell, workspace, GPUI smoke window, quality gates | 2026-11-25 |
| M1 | Headless vault: I/O, Markdown/frontmatter, SQLite + FTS index, CLI | 2026-11-25 |
| M2 | Walking skeleton UI: shell, palette, editor with atomic save, settings | 2026-11-25 |
| M3 | Tasks: parser, toggle, capture, agenda | 2026-11-25 |
| M4 | Calendar: iCalendar model, vdir, views, editor, reminders, ICS; CalDAV (dormant) | 2026-11-25 |
| M5 | Projects and read-only git (board, timeline, forge later removed by M10) | 2026-11-26 |
| M6 | WebDAV/Drive sync, OAuth, keyring (sync dormant since D-0034) | 2026-11-26 |
| M7 | Editor v1: installable build, full-text search, wikilinks and backlinks | 2026-12-07 |
| M8 | Tabs, dirty-state dialogs, vault tree, UI polish, one size scale | 2026-12-11 |
| M9 | Live Preview on zorite, gpui-kit 0.13 / Rust 1.100, setup window | 2026-12-12 |
| M10 | Projects as folders, Tasks pane, due dates, workspace state | 2026-12-10 |
| M11 | Markdown-first surfaces: one Tasks pane, Day list, multi-day events | 2026-12-10 |
| M12 | Course workspace: events link to a vault path | 2026-12-10 |
| M13 | Renames rewrite links | 2026-12-10 |
| M14 | Garden view | 2026-12-10 |
| M15 | Overhaul: tabs for everything, project registry and hub, `.ksic/` storage | 2026-12-12 |
| M16–M24 | Student fit: recurrence, timetable capture, daily notes, templates, image paste, hardening, RAM diet | 2026-12-13 |
| M25–M28 | Isometric garden, finish pass, calendar repeat/reminder, garden polish | 2026-12-14 |
| M29 | Release completeness: data safety and dead ends across the app | 2026-12-14 |
| M30 | Preview release: clean-vault walk, crash safety, odd vaults, Nix install, audits | 2026-12-14 (publish pending) |
| M31 | Docs cleanup: one architecture doc, short plan, archive | 2026-12-14 |
| M32 | Performance run 5 and RAM run 2 (in-use memory -45%); the Garden as a pannable small world | 2026-12-15 |
| M33 | Math: formulas typeset in Live mode; one form to insert and edit them, as LaTeX or Word-style boxes with a gallery (D-0060) | 2026-12-15 |
| M35 | Drawings: SVG files with the scene embedded, `app-draw`, the drawing tab, diagrams (bound arrows, snapping, groups, stencils), drawings in notes, PNG export; M35-009 heavy-board spatial index/raster tiles and Excalidraw-level features (styles, text, arrow types, rotation, clipboard, export, properties panel) | 2026-12-15 |
| M36 | First-run welcome guide: notes, capture, calendar and real garden stages, `welcome-seen` marker, Help replay | 2026-12-15 |
| M37 | In-app window bar on client-side decorations for the workspace and setup windows (D-0063) | 2026-12-15 |
| M39 | Cut projects, tasks and capture: notes, a plain `.ics` calendar with note links, the Garden (D-0064) | 2026-12-16 |
| M40 | Notes reference calendar events | 2026-12-16 |
| M41 | Vault tree type icons, unsupported-file tabs and Show file extensions | 2026-12-16 |
| M42 | Faster start, leaner idle memory, one precompiled shader module | 2026-12-16 |
| M43 | Dialog form standard: required marks, disabled primaries, fixed sentence errors | 2026-12-16 |
| M44 | Sidebar drag-to-move, drag preview motion, edge autoscroll and fluid tree scrolling | 2026-12-16 |
| M45 | Math form polish: required field labels, dialog role, scale tokens | 2026-12-16 |
| M46 | Release packaging for non-NixOS hosts (Flatpak) | 2026-12-16 |
| M47 | PDF viewer: lazy hayro rendering, bounded cache, fit width, zoom and page indicator (D-0068) | 2026-12-16 |
| M48 | Split view, tab drag between panes and tear-off windows | 2026-12-16 |
| M49 | PDF viewer and tab drag performance pass: streamed page jobs, visible-only caches, carried tear-off state, background workspace saves | 2026-12-16 |
| M50 | Tab strip, split pane and drop motion on one figure | 2026-12-16 |
| M51 | Open a note and repaint it faster; the editor's per-row memory | 2026-12-17 |
| M52 | GPU blocks, shaping cache and cheaper keystrokes in large notes | 2026-12-17 |
| M53 | Ultra-lightweight pass: 9.8 MB idle, 6 wake-ups a second (D-0070, D-0071) | 2026-12-17 |
| M54 | Release 0.1.3-preview, performance first | 2026-12-17 |
| M55 | Custom themes: 373 bundled base16 schemes and user files, live-preview picker, welcome step, Create a theme guide | 2026-12-18 |
| M56 | Instant theme picker | 2026-12-18 |
| M57 | Release 0.1.4-preview, 375 themes | 2026-12-18 |

Finished plans and spikes are in [archive/](archive/).
