---
id: M8-009
title: Virtualized vault tree
phase: M8
status: done
depends_on: [M8-008]
branch: task/M8-008-open-path-perf
---

## Goal

The Notes tree costs the same per frame at 5,000 notes as at 50: it is flattened
only when its data changes, and only the rows in view are built.

## Context

- `M8-008` measured the tree at 1.2 ms per `tree_rows` call on a 5,000-note
  vault, and `notes_body` called it in every frame and built one element per row.
  The module carried a `shortcut:` recording exactly that limit.
- 1.2 ms is a seventh of a 60 fps frame, and 5,050 elements per frame is the part
  a person feels: scrolling and typing both re-render the whole sidebar.

## Scope

In:

- `TreeRows` caches the flattened rows and one size per row; `TreeRow` owns its
  path so the cache can outlive the borrow of the vault lists.
- `rebuild_tree()` refreshes the cache from the vault lists, the folded folders and
  the zoom. It runs where that data changes:
  - a new `VaultView` (`Shell::new`, `reload`) — the full list is replaced;
  - `reload_tree` — the watcher and the create/rename/trash actions;
  - a note appended in place (sidebar create, task capture);
  - `toggle_folder`, `expand_to`, `remap_collapsed`, `set_zoom`.
- `notes_body` renders a `v_virtual_list` over the cached rows, so only the visible
  range becomes elements. Row ids, menu wiring, selection and the empty state are
  unchanged.
- `move_selection` reads the cached rows instead of rebuilding them on every arrow
  key.
- Tests: the tree renders the first row and not one far below the viewport.

Out:

- Sorting, folding and selection rules; drag/drop; per-row widgets; tab or project
  lists.

## Acceptance criteria

- [x] The tree is flattened on a data change, not per frame.
- [x] Only the rows in view are built into elements.
- [x] Every path that changes the note list or folding refreshes the cache.
- [x] Row identity, menus, folding and selection behave as before.
- [x] `./scripts/check.sh` passes and the app runs against a 5,000-note vault.

## Verification

```
nix develop -c cargo nextest run -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-08 agent: cut from the M8-008 findings list, where the tree was the
  largest remaining scaling problem.
- 2026-12-08 agent: replaced the per-frame rebuild and full render with the cached
  rows and `v_virtual_list`. Two tests failed on the first run because the cache is
  invalidated explicitly: `create_note` reloads the tree, but quick capture inserts
  the note into the list in place (`tasks.rs`) and `reload` replaces the whole
  `VaultView` (`editor.rs`). Both now rebuild, as does the sidebar's own note append.
  The failing tests (`quick_capture_creates_inbox_and_appends_in_order`,
  `ctrl_enter_creates_a_missing_wikilink_once`) were exactly the regression tests
  the cache needed, and pass now.

## Result

Landed on `main` with M8-008, which it shares a landing with because the cache and the
open-path changes meet in the same files.

- Flattening: 1.2 ms per call, now paid on a tree change instead of every frame
  (5,000 notes, 50 folders, release build, throwaway harness).
- Rows built per frame: 5,050 (`AnyElement`s with click handlers, hover styles and
  context menus) down to the ~30 in view.
- `app-ui` tests: 142 pass, including the new viewport test.
- Ran the app on the 5,000-note vault under X11: clicking a row opens that note and
  moves the highlight, wheel scrolling reaches rows thousands deep, collapsing a
  folder reflows the list, and a row right-click still shows its menu.
- Not verified interactively: the new-entry menu on the empty space below the rows.
  The X11 harness stopped delivering input once a context menu opened. The handler is
  still on the same `note-list` element, and row right-clicks (children of the list)
  reach their handler, so the parent menu path is unchanged.

Follow-up worth knowing: the cache is invalidated by hand, so any new path that
edits `VaultView::notes` or `folders` must call `rebuild_tree`. A stale cache shows
as a missing or extra row after that action; the viewport test and the create,
capture and reload tests cover the paths that exist today.
