# D-0045: One navigation model: the sidebar navigates, the main area shows

- Status: accepted (2026-12-13, shipped code depends on it)
- Date: 2026-12-12
- Task: M15-003
- Amends: D-0039 (surface rule), DESIGN "Structure"

## Context

Six sidebar panes behave three ways. Notes, Tasks, Projects and Links are lenses that swap
the 248px sidebar and never touch the content area; Calendar and Garden swap the sidebar
and open a dashboard tab; a project click opens a background tab and the editor stays. A
click does not say what it did. The sidebar is also asked to be a dashboard: task rows
truncate, project rows carry a name and a count, and the Day list is a strip beside a
large month grid. Five ways to navigate (rail, menu, "Go to note" bar, palette, tab
strip) have no primary one. `docs/archive/plans/overhaul.md` records the observations.

## Decision

- **The sidebar navigates; the main area shows; everything in the main area is a tab.**
  The sidebar is the Notes tree only: no switcher, no second lens. Search is a palette
  mode. Selecting a folder or note never opens something else behind the user's back.
- **One `Tab` enum** (a note or a view) replaces `showing_view`, `project_open`, the
  `calendar` special case and DESIGN's "lens vs destination" rule. View tabs are Home,
  Tasks, Calendar, Projects, Garden and a project hub. Tab order persists in
  `.ksic/workspace.json`.
- **Tab identity:** each view kind is a singleton (opening Tasks again focuses it); a
  project hub is one tab per project folder; a note is one tab per file. Project tabs are
  titled by the project name.
- **Rail = five cells:** Notes (toggles the sidebar), Home, Tasks, Calendar, Projects.
  Garden is palette-only plus a quiet Home footer link. The Links pane is deleted. The
  hamburger menu keeps app actions, not navigation. Rail and palette are the primary ways
  in; the tab strip is where you are; "Go to note" stays as the palette's note mode, not a
  second bar.
- **Right panel** (toggle): Backlinks and Outline for the active note. It exists only
  while a note tab is active; on a view tab it is hidden, not closed, and returns with the
  same state on the next note.
- **Default tab on open:** restore the last-open tabs; open Home when there are none.
  Home never overrides a working set and stays one rail click away.
- **Delivery is staged.** M15-003 swaps the model with behaviour parity while the
  Tasks/Calendar/Projects sidebar panes still exist. M15-004, 006 and 007 each remove one
  pane, so "sidebar = Notes tree only" is true from M15-007. Action names keep working:
  new names are added, old ones alias.

## Consequences

A click does one thing, and views sit side by side as tabs without losing the open note.
Wide views stop being squeezed into 248px. The cost is the largest structural change in
the plan: the shell's core state (`shell/mod.rs`, about 1.3k lines; `tests.rs`, about 10k)
moves in M15-003, so it is a no-visual-change parity task with the tests ported first and
split per view. DESIGN's Structure section is rewritten in M15-011. Revisit the
five-cell rail if a sixth first-class view appears.
