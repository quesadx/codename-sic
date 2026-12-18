# ksic — plan

## Where we are

**0.1.0-preview is built and on `main`** (gate: [M30](#history)). Publishing it is
[M30-005](tasks/M30-005-public-release.md), which waits on the user's go-ahead to tag and
release. **M34 is open**: the same app in the browser on a Nextcloud vault, and desktop
Nextcloud sync ([D-0058](decisions/0058-web-build-nextcloud.md)). Gate: one vault edited
in the desktop app and in a browser, round-tripping through Nextcloud. Google Drive and
CalDAV stay dormant (D-0034). **M36** adds the first-run welcome guide (live steps
after a vault opens, replayable from Help); its polish pass (M36-002) is done, and M36-003 polished the Garden (free pan,
fuller wood, a Legend, names under the beds). M35-010 finished the drawing inspector
redesign, its animated hide/show and the right panel's width motion; M35-011 snapped the
drawing inspector to the middle-left edge and flattened the toolbar and zoom/export bar
into flush sectioned bars. M37-001 gives Linux windows app-drawn chrome: under
client-side decorations the existing top bar and a matching setup bar carry drag and
window controls (D-0063); `run-with-toolbar` forces the bar under server-side fallback. M37-006 gives the Garden a
time of day: a colour grade with soft sun-led shadows, auto or pinned. M37-007 repaints it:
a three-tone palette per hour (golden hour is red, orange and yellow) eased across the day on a pane
that barely moves, chubby pines with a lit half, and a rose, lily or sunflower for each note by its
name. M37-008 turns the Garden's Legend into an illustrated key: nine rows, each picture painted by
the world's own plant, tree and bed pieces, docked flush in the corner, with no key list. M37-009 redraws the flowers as one family: a
silhouette, a lit part and an eye, tapered stems and pointed leaves. M37-010 gives the Garden a wind
that follows the date and the clock (still days and windy ones; View > Garden wind switches it off);
[M37-011](tasks/M37-011-garden-canvas-view.md) would make it repaint only the canvas (measured
since: the shell is 1.9% of a core on a windy day, so it is likely to close). M37-012 makes the
Garden open at once: a return to its tab, a split pane and a window the tab is dragged into read
nothing again (a vault epoch decides; the live view travels with a torn-off tab), the world is laid
out in the background, a layout drops from 543 to 35 ms and a zoom step from 543 to 0.6 ms for
5,000 notes (PERFORMANCE.md Run 18), and Escape no longer closes the Garden tab. M37-014 makes a bed that grows into a neighbour (new
notes in the root) move only what is in its way, and a reload no longer slides the world. M41-001 gives
the Notes tree type icons for notes, drawings and other vault files, and opens
unsupported files on a quiet tab that says the type is not supported; M41-002 adds
View > Show file extensions (and the `Toggle file extensions` palette command).
M43-001 gives every dialog and one-line prompt one form standard: danger `*` required
marks, placeholders that describe values, disabled primaries until required fields are
filled, and sentence errors fixed above the footer outside scrolling fields.
M44-001 makes the Notes tree glide on the app's smooth-wheel figure and drag rows onto
folders or the root to move them. M45-001 polishes the math form's labels, roles and sizes.
M47 (done) adds the native PDF viewer: `.pdf` files open in a file tab, lazily rasterising
only the visible pages with pure-Rust `hayro`, a bounded page cache, fit-width layout,
zoom, a page indicator and error/empty states (D-0068).
M48-001 adds tab drags: drag a tab to a side for a persistent split pane, drag it
outside the window to tear it off into a new window, and guard unsaved work across
windows.
M49-001 optimizes the M47 PDF viewer and M48 tab drags: streamed per-page raster jobs
with closest-first ordering and stale-result drops, visible-only page caches, PDF state
and vault listings carried into torn-off windows, and background coalesced workspace
saves.
M50-001 moves the tab strip and split pane on the same figure: a tab that leaves the
strip collapses its slot and the tabs after it slide over, a tab that rejoins grows back,
a split pane slides open and shut with its content, and the split drop zone matches the
notes tree's drop target. The M39-002 index-open flake that left its gate red is fixed.
M51-001 measures opening and repainting a note and trims the work that grew with its size:
a 1 MB note's frame drops about a quarter (200 KB: -26%, 20 KB: -16%); start time and idle
RAM are unchanged (PERFORMANCE.md Run 10).
M52-001 drops the per-tab second copy of a note (1 MB open -3.0 MiB) and
cuts 4.1 MB of idle GPU memory (D-0069) (44.6 -> 40.5 MB). M52-002 reuses a note's
shaping across frames: a 1 MB note's steady frame 31 -> 7.7 ms, 200 KB 6.6 -> 1.9 ms, 20 KB
1.5 -> 0.94 ms, memory unchanged (PERFORMANCE.md Run 12). M52-003 cuts a 1 MB note's
keystroke 47 -> 35 ms (200 KB 9.9 -> 7.9 ms) and replays every provider in that cache (Run 13).

**M53-001 is done** (D-0070 and D-0071 accepted): idle `RssAnon` 13.2 -> 9.8 MB, idle wake-ups
32.6 -> 6.0 a second, first render 63 -> 58 ms (RAM.md and PERFORMANCE.md Run 14).

**0.1.3-preview ([M54-001](tasks/M54-001-release-0.1.3.md))** re-measured the release (60 ms to first frame, 9.8 MB idle, 6 wake-ups a second, unchanged from M53-001), regenerates the README screenshots with `scripts/screenshots.sh` and the Performance table with `scripts/perf.sh`.

**[M55-001](tasks/M55-001-custom-themes.md) (custom themes)** adds 373 bundled base16
schemes (17.7 KB, read by offset), a user's own base16 files, a live-preview picker (View >
Theme…, `Choose theme`), a fourth welcome step and Help > Create a theme; every scheme's
contrast is derived and tested.

**[M56-001](tasks/M56-001-instant-themes.md) (instant themes)**: the theme picker costs one cheap frame
(a highlight step 17-23 -> 1.7 ms, open 14-19 -> 5 ms; PERFORMANCE.md Run 21). Picker rows lost their swatch strip.

**0.1.4-preview ([M57-001](tasks/M57-001-release-0.1.4.md))** ships the 375 themes and the instant picker; idle start and memory unchanged (61 ms, 9.9 MB, Run 22).

**M39 is open** on an unmerged branch: [M39-001](tasks/M39-001-cut-projects-tasks.md)
cut projects, tasks and capture (D-0064). ksic is now notes, a plain `.ics` calendar
whose events link to notes, and the Garden; the branch waits for the user's review.

`./scripts/status.sh` is the live board; this file holds only what it cannot.

## Next

1. [M34-005](tasks/M34-005-web-webdav-vault.md) — the browser opens a Nextcloud vault.
2. [M34-006](tasks/M34-006-ksic-serve.md) — `ksic serve`: bundle plus Nextcloud proxy.
3. [M34-007](tasks/M34-007-desktop-nextcloud-sync.md) — desktop Nextcloud sync (independent of 002–006).

Then the release track:

1. [M30-005](tasks/M30-005-public-release.md) — tag and publish the preview (user go-ahead).
2. [M30-009](tasks/M30-009-audit-follow-ups.md) — rough edges from the second preview
   audit (calendar and flow; its task and project items lapsed with D-0064). Split it
   into tasks if one item grows.

Backlog, unscheduled (each needs a task file before work starts):

- Edit one occurrence of a repeating event; edit a series with moved occurrences.
- A time-zone picker for new events.
- Screen-reader text for the editors.
- Exports (HTML, PDF, DOCX, CSV), an updater, AppImage and platform installers.
- Split tear-off and tab swap on the strip figure: [M50-002](tasks/M50-002-split-tearoff-swap-motion.md).
- Google Drive and CalDAV sync: post-v1, decide keep or delete (Nextcloud is M34).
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
| M41 | Vault tree type icons, unsupported-file tabs and Show file extensions | 2026-12-16 |
| M43 | Dialog form standard: required marks, disabled primaries, fixed sentence errors | 2026-12-16 |
| M44 | Sidebar drag-to-move, drag preview motion, edge autoscroll and fluid tree scrolling | 2026-12-16 |
| M45 | Math form polish: required field labels, dialog role, scale tokens | 2026-12-16 |
| M47 | PDF viewer: lazy hayro rendering, bounded cache, fit width, zoom and page indicator (D-0068) | 2026-12-16 |
| M48 | Split view, tab drag between panes and tear-off windows | 2026-12-16 |
| M49 | PDF viewer and tab drag performance pass: streamed page jobs, visible-only caches, carried tear-off state, background workspace saves | 2026-12-16 |
| M55 | Custom themes: 373 bundled base16 schemes and user files, live-preview picker, welcome step, Create a theme guide | 2026-12-18 |

Finished plans and spikes are in [archive/](archive/).
