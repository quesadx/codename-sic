# Plan: make ksic win for a university student

Status: executed 2026-12-13 except M18-003 (drag, cut), M21-003 (image paste, filed `todo`), M18-004/005 (follow-ups). D-0051 and D-0052 record the decisions. Originally proposed 2026-12-13. Source: architecture and flow review against the persona
below. Nothing here changes the stack; the one decision it asks for is marked **ADR**.

## Persona and bar

A uni student: 5-8 courses a semester, 10-30 git repos (mostly outside any notes folder),
a weekly timetable, deadlines. Today: Obsidian + FullCalendar. ksic wins if switching costs
less than an afternoon and a normal week is faster. Speed and RAM are already ksic's edge
(RAM.md: 94 MB resident); this plan spends none of that budget.

## What is already right (keep)

- Files are truth, SQLite disposable, atomic writes, `.ksic/` the only metadata, no marker
  files in repos (D-0046/D-0048).
- A semester is a folder, a course is a project folder, task/event membership is a path
  prefix. No extra entities.
- One capture prompt for tasks and events; Home answers "what now?".

## Gaps, ranked by what a student hits first

| # | Gap | Evidence | Why it loses to Obsidian + FullCalendar |
|---|---|---|---|
| 1 | Recurring events are not expanded | PRODUCT: "Recurrence is marked, not expanded" | A timetable is weekly lectures. ksic shows one occurrence. FullCalendar expands. This alone blocks switching. |
| 2 | New files from outside are invisible until restart | M16-001 `todo`; no watcher in `app-ui` | `git pull`, Syncthing, phone edits. Silent staleness erodes trust. The watcher exists in `app-runtime`. |
| 3 | Repos outside the vault are manual | `app-projects::discover` only sees `.git` inside the vault; `repo:` set per project | 20 repos = 20 manual links. Course to repo mapping is by hand. |
| 4 | No daily note, templates or image paste | no code for any of them | Everyday Obsidian habits; lecture notes need all three. |
| 5 | Notes cannot see their events | link is event to path only (D-0040) | Opening a course note does not show its exam. Rename rewrites wikilinks (D-0042) but leaves event links stale, so the two link kinds behave differently. |
| 6 | "Lightweight" is undercut by dormant code | `app-sync` 2.9k lines, CalDAV, keyring, opendal, reqwest compiled in; release binary 57 MB | Dormant until after v1 (D-0034) but paid for on every build and download. |
| 7 | Positioning says "developers" | PRODUCT Users | The persona is a student who codes; copy and onboarding should say so. |

Events as `.ics` (not notes) is a deliberate trade: standard, phone-calendar compatible,
byte-preserving. Keep it (**ADR**: record "events stay `.ics`"; no FullCalendar import or
mirroring). The cost is gap 5, fixed below without a second store.

## Phases (smallest first; each one shippable)

### M17 Trust (1 task, already filed)

- M16-001 external changes: wire the existing `app-runtime` watcher into the shell reload.
  Gate: a file added by `git pull` shows in tree, switcher and Tasks in under a second; a
  dirty buffer is never overwritten.

### M18 Semester calendar (the switching blocker)

- **M18-001 expand recurrence for display.** Check whether `calcard` already expands
  RRULE/EXDATE before adding the `rrule` crate. Expand only the visible range, in month,
  week and Day list. Edits still apply to the whole series; "skip this one" writes an
  EXDATE. No per-instance overrides yet.
  `shortcut: no RECURRENCE-ID overrides, upgrade when a student needs to move one lecture.`
- **M18-002 weekly timetable from the prompt.** Extend the capture parser:
  `Algorithms mon,wed 10:00-11:30 until 2027-05-30` writes one recurring event linked to
  the active course. Reuses the M15-010 event path.
- **M18-003 drag to move/resize** in the week grid (stretch; skip if the hit-test cost is
  high).
  Gate: a semester of 6 courses entered in under 5 minutes shows every lecture on every
  week; 12 weeks x 6 courses renders with no frame over 16 ms.

### M19 Notes and events agree

- **M19-001 event links follow renames.** Extend D-0042's pass to `X-SIC-LINK`
  (amends D-0040's "not rewritten"). One behavior for all links.
- **M19-002 note shows its events.** Right panel on a note tab lists events whose link is
  this note or its folder; reverse lookup over the loaded events, no table.
  Gate: rename a linked note and its event still opens it; a course note lists its exam.

### M20 Courses and repos

- **M20-001 repos root.** One setting `repos_root` (e.g. `~/code`); scan one level for
  `.git`; list them as linkable repos, offer them in the course's repo picker. No
  registration of each repo, no writes inside them.
- **M20-002 New course.** One palette flow: course name, optional repo (picker), optional
  timetable line, creates the folder, registers it, writes the events.
  Gate: a new student sets up 6 courses and their repos in under 10 minutes, `git status`
  clean in every repo.

### M21 Note-taking habits

- **M21-001 daily note.** One command and a keybinding; settings `daily_folder` and
  `daily_format`; creates once, then opens.
- **M21-002 templates.** A `Templates/` folder of ordinary `.md`; "New from template"
  replaces `{{title}}` and `{{date}}`. No scripting.
- **M21-003 image paste.** Clipboard image to `attachments/` (setting), insert the embed.
  Check that embed rendering already shows it.
  Gate: a lecture note from template with a pasted slide screenshot survives a restart
  and a `git pull`.

### M22 Weight

- **M22-001 gate dormant sync.** Cargo feature `sync`, off by default; measure binary size
  and clean build time before and after and log them in RAM.md. If nobody asks for sync by
  the v1.1 review, delete the crates (the code stays in git history).
  `shortcut: feature flag instead of deleting, upgrade to deletion when sync is formally dropped.`
- **M22-002 docs.** PRODUCT Users names students who code; remove stale Agenda/Links
  pane mentions in PERFORMANCE.md.

## Order and cuts

M17, then M18-001/002 (the blocker), then M19, M20, M21, M22. Cut first if time is short:
M18-003, M21-003, M22-002. Do not add: plugin runtime, mobile, a graph beyond the Garden,
remote sync, a second event store.

## Verification

Each task keeps AGENTS.md's gate (`./scripts/check.sh`) and records a stopwatch or
screenshot result for its phase gate. Re-run the RAM.md idle measurement after M18 and
M22; resident memory must not rise more than 5 MB over 94 MB.
