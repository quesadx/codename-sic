---
id: M15-001
title: Plumbing hidden
phase: M15
status: done
depends_on: []
branch: task/M15-001-plumbing-hidden
---

## Goal

`calendar/` and `.ksic/` never surface as a note, folder, plant, search hit or tab title.

## Context

- `docs/archive/plans/overhaul.md` ("Plumbing, made clean"): `calendar/` shows in the tree and
  `.ksic/` can reach the Garden and search. Events stay in `calendar/` (D-0048); only the
  view changes.
- `_project.md` is not filtered here. It keeps working as the project marker until
  M15-007 drops it, then it is an ordinary note.
- Project tabs are titled by the project name, not `_project.md`.

## Scope

In: the tree builder and the note walk filters, Garden/search inputs, project tab titles,
tests.

Out: moving `calendar/`, any `_project.md` change, the index schema.

## Acceptance criteria

- [x] `calendar/` and `.ksic/` are absent from the vault tree.
- [x] Neither appears as a Garden plant, a search hit or a quick-switcher row.
- [x] A project tab is titled by the project name, never `_project.md`.
- [x] Calendar events still load, write and delete in `calendar/`; no file moves.
- [x] `_project.md` still marks projects and still opens (unchanged behaviour).
- [x] Tests cover the filter in the tree, the note walk and the tab title.
- [x] X11 screenshot of the tree on a vault with `calendar/` and `.ksic/` recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: started. D-0045…D-0048 are still `proposed`; the user named this
  task explicitly and it changes no stack or decision, so it went ahead. The ADRs stay
  `proposed`.
- 2026-12-12 agent: one filter in `Vault::walk` (`app-core/src/vault.rs`) now skips the
  root `calendar/` and `.ksic/`. Every consumer lists through it (tree, quick switcher,
  index, so search and Garden, sync, CLI), so no per-surface code was needed. `.ksic/`
  was already hidden by the dotfile rule; it is now named too. Only the root
  `calendar/` is plumbing: `Uni/calendar/` stays the user's own folder. A stale index row
  for a note under `calendar/` is reconciled away by the next rescan.
- 2026-12-12 agent: the project tab fell back to the file stem of the marker
  (`_project`) while the project list was loading or errored. `project_tab_title`
  (`app-ui/src/shell/format.rs`) now names it by the folder, and the vault name for a root
  marker. The note tab for `_project.md` itself is unchanged.
- 2026-12-12 agent: tests: `app-core/tests/vault.rs` (`ksic_plumbing_is_never_listed`,
  `only_the_root_calendar_folder_is_plumbing`) and `app-ui` shell tests
  (`the_tree_hides_calendar_and_ksic`, `the_quick_switcher_skips_calendar_and_ksic`,
  `search_never_finds_calendar_or_ksic_notes`, `the_garden_has_no_plumbing_plants`,
  `a_stale_index_row_for_plumbing_is_dropped_on_rescan`,
  `a_project_tab_is_named_by_its_folder_never_its_marker`,
  `the_project_tab_never_reads_project`). With the `vault.rs` change reverted, the five
  surface tests fail; with it they pass. Calendar load, write and delete are covered by
  the existing calendar tests and are untouched.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passes ("all checks passed").
- 2026-12-12 agent: Xephyr evidence on a vault with `calendar/exam.ics`, `calendar/stray.md`,
  `.ksic/state.md` and `.ksic/workspace.json` (screens under `/tmp/claude-1000/-home-quesadx-github-codename-sic/0ca147ba-8ce5-47f2-8f73-b89c16b426b4/scratchpad/evidence/`):
  `tree.png` shows Notes, Projects/Compilers and Home with `4 notes` and no `calendar` or
  `.ksic`; `search.png` for `plumbingneedle` finds only `Home.md` (1 match);
  `garden.png` shows 4 plants and none from the plumbing folders; `project.png` shows the
  project tab titled `Compilers`; `calendar.png` still shows the `Exam` event from the
  hidden `calendar/`.

## Result

`calendar/` (vault root) and `.ksic/` no longer surface in the tree, quick switcher,
search, Garden, index or sync listing, and a project tab is named by its folder. Events
still live in `calendar/` and `_project.md` still marks projects. No file moved and the
index schema is unchanged. Follow-up: none; M15-002 is next.
