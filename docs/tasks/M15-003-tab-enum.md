---
id: M15-003
title: One Tab enum
phase: M15
status: done
depends_on: [M15-002]
branch: task/M15-003-tab-enum
---

## Goal

Notes and the existing destinations are one `Tab` enum with singleton rules, replacing
`showing_view`, `project_open` and the lens/destination rule, with no visible change.
D-0045 must be accepted before this starts.

## Context

- This is the riskiest task in M15: the shell's core state (`shell/mod.rs`, about 1.3k
  lines; `tests.rs`, about 10k). It is a behaviour-parity change.
- The Tasks/Calendar/Projects sidebar panes stay until M15-004/006/007 replace them; the
  "sidebar = Notes tree only" rule becomes true from M15-007.
- Tab identity: a view kind is a singleton, a project hub is one tab per project folder,
  a note is one tab per file.
- Until Home lands in M15-009, an empty restore opens today's default.

## Scope

In: the `Tab` enum and its singleton/identity rules, deleting `showing_view` and
`project_open`, the `calendar` special case and the lens rule from code and DESIGN's
text for it, last-open tab restore through `workspace.json`, porting and splitting the
shell tests per view.

Out: new views, rail changes, removing any sidebar pane, visual changes.

## Acceptance criteria

- [x] Tests are ported and split per view first, and pass against the old model before the
      swap.
- [x] `showing_view`, `project_open` and the lens rule no longer exist in `app-ui`.
- [x] Opening an existing view focuses its tab instead of opening a second; a hub is one
      tab per project folder; a note is one tab per file.
- [x] Last-open tabs and their order restore on restart; with none, the app opens the
      current default.
- [x] A dirty note tab keeps the Save / Discard / Cancel flows unchanged.
- [x] Action names keep working; any renamed one is aliased.
- [x] No visual change; X11 before/after screenshots recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: started on the user's instruction. D-0045 is still `proposed` (as it
  was for M15-001 and M15-002); nothing in this task contradicts it.
- 2026-12-12 agent: baseline on `main` (cd300eb), `cargo test -p app-ui`: 307 passed.
- 2026-12-12 agent: split `shell/tests.rs` (11k lines, 276 tests) into `shell/tests/`:
  `mod.rs` holds every helper and fixture, then `notes`, `note_tabs`, `calendar_tab`,
  `tasks_pane`, `projects_pane`, `garden_tab`, `links`, `palette_search`, `vault_tree` and
  `chrome`. A mechanical move by script, bodies byte-identical: 307 passed on the old code.
- 2026-12-12 agent: ported the tests to read tab state through accessors in `tests/mod.rs`
  (`note_count`, `note_at`, `view_active`, `calendar_tab`, `project_tab`, `view_tab_index`,
  `set_project_tab`) instead of `tabs`, `showing_view`, `project_open`, `calendar` and
  `is_dashboard_open`. 307 passed on the old code before the swap.
- 2026-12-12 agent: the swap. `tabs: Vec<Tab>` with `Tab::{Note, Calendar, Project,
  Garden}`; `showing_view`, `project_open`, the `calendar` and `garden` view slots, the
  `ViewTab` enum and `is_dashboard_open` are gone. Two pointers: `selected` is the tab on
  the content surface (any kind); `active` stays "the note you are in", kept while a view
  is selected, because capture, the Links pane, the File menu and `ctrl-s` act on it
  today. That keeps those behaviours exact; D-0045 narrows them to the selected tab with
  Tasks and Home (M15-005, M15-009). A project page is keyed by its marker path until the
  registry replaces that in M15-007.
- 2026-12-12 agent: `workspace.json` stores any tab. `tabs` is a list of `TabEntry`: a
  bare string is a note (the only form older files used, so they load unchanged) and
  `{"view":"calendar"}`, `{"view":"garden"}` and `{"view":"project","folder":"Uni/A"}` are
  views; `active` is a `TabEntry`. An unknown view kind reads as `Unknown` and is skipped,
  so a newer file never blanks the strip. Restore drops missing notes, unknown kinds and
  repeats, then enters the selected view like a click on its tab (pane, loads, focus).
- 2026-12-12 agent: result of the swap on the ported tests: 306 of 307 passed. The one
  failure asserted the old single-slot rule (a project opened from the calendar's link
  chip discarded the calendar). Updated it to assert the page is selected and the
  calendar tab stays. Added `tests/tab_model.rs` (10 tests): a view opens once, one page
  tab per project folder, closing a selected view returns to the note you are in, ctrl-tab
  walks notes and views, strip order saved and restored, unknown or missing tabs dropped,
  an older note-only file restores, no saved strip opens the first note, a restored
  calendar reads its events, renaming a project folder moves its page tab. 317 passed.
- 2026-12-12 agent: behaviour that changes on purpose, all from views now coexisting (the
  model D-0045 asks for): opening the Calendar, a project or the Garden no longer replaces
  the other view; a note opened after a view sits after it in the strip (tabs keep the
  order they opened in, the view was always last before); `ctrl-tab` walks every tab in
  strip order, not only notes; closing the selected view returns to the note you are in,
  else the nearest tab; view tab ids are `tab-close:view:calendar`, `...:garden` and
  `...:project:<marker>`. Nothing else was found to differ.
- 2026-12-12 agent: DESIGN's lens paragraph rewritten as the tab rule (the rest of the
  M15 DESIGN amendments stay with M15-011). `rg 'showing_view|project_open|lens'
  app-ui/src` finds nothing.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passed (formatting, clippy -D warnings,
  tests, doctests, unused dependencies, licences, task board, dependency policy); 596
  workspace tests passed.
- 2026-12-12 agent: `graphify update .` refreshed the code graph (the commit hooks had
  already rebuilt it). The semantic doc pass of `/graphify . --update` was not run: the
  manifest reports about 120 docs and images as changed, so it is a full extraction with
  LLM subagents, as in M14-001's log. The graph is untracked and never a source of truth.
- 2026-12-12 agent: X11 evidence under Xephyr `:177`, old binary built from `main`
  (`cd300eb`) and the new one from this branch, same vault and keys, screenshots in
  `/tmp/claude-1000/-home-quesadx-github-codename-sic/16d3c546-e68d-4c6b-9541-2e8118c4e6fe/scratchpad/shots/`:
  - `old-04-project-page.png` / `new-04-project-page.png`: the project page after
    `ctrl-shift-b`, Enter. Pixel-identical page, sidebar, header and status bar; the new
    strip adds the Calendar tab opened earlier beside it.
  - `old-05-calendar-again.png` / `new-05-calendar-again.png`: `ctrl-shift-c` again. The
    month grid, Day list and status line are identical; the old strip replaced the project
    page with Calendar, the new one keeps `api-gateway` as its own tab.
  - `old-06-note-behind-calendar.png` / `new-07-ctrl-w.png`: an unselected trailing tab
    renders the same stretched cell with the dropdown, so the strip look is unchanged.
  - `new-06-restored.png`: after quitting and relaunching, the app opens on the Calendar
    with all three tabs (`.ksic/workspace.json` held `Daily/2026-12-12.md`, the calendar
    and the `work/api-gateway` page). `ctrl-w` on it returned to the note
    (`new-07-ctrl-w.png`) and rewrote the file without the calendar.

## Result

Notes, Calendar, Garden and project pages are one `Tab` enum with singleton rules (a view
once, a page per project folder, a note per file). `showing_view`, `project_open`, the
view slots and the lens rule are gone from `app-ui`, last-open tabs restore through
`.ksic/workspace.json`, and every dirty-note flow passes its unchanged tests. The shell
tests are split per view and read tabs through accessors. 317 `app-ui` tests and the full
check pass; the screenshots match the old app pixel for pixel except for the intended
coexisting tabs.

Follow-ups, already planned: M15-005 narrows capture to the selected tab; M15-004, 006
and 007 turn the Tasks, Calendar and Projects panes into tabs; M15-007 re-keys project
pages by folder; M15-009 retires the `active`-behind-a-view pointer with the right panel.
D-0045 is still `proposed`; it needs the user's acceptance before M15-004.
