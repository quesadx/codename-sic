# sic — performance log

Append-only record of measured performance work. This is Run 1. Each run starts by
re-measuring, verifies ideas against the current code, and never deletes an entry.

## Environment

- NixOS Linux 7.3.6-zen1, x86_64, AMD Ryzen 5 7530U (6 cores / 12 threads), 14 GB RAM.
- Rust 1.99.1, edition 2024.
- UI: GPUI through `gpui-kit` 0.11.0 (`gpui-pre` 0.3.14), `gpui-base` 0.11.0.
- Data benchmarks: release, warm page cache, medians of 5, fixture
  `/tmp/sic-bench/vault` from M8-008 (5,000 notes, 50 folders, 20 MB, 10,000 tasks).
- UI frame benchmarks: the headless `#[gpui_kit::test]` harness (test profile), medians
  of 100 frames over 400 notes with 25 tasks each (10,000 task rows).

## Essential parts

1. **Startup** — `app_ui::run` → `app_runtime::init` → `Shell::new`: one vault walk
   (`Vault::list_entries`), the first note read, tree flatten and the first frame.
2. **Render loop** — `Shell::render`: top bar, sidebar pane (Notes tree, Tasks,
   Agenda, Calendar, Projects, Links), content (editor, reading preview, dashboard),
   status bar and palette. Any `cx.notify()` rebuilds the visible surface.
3. **Typing and saving** — `EditorState` change events notify the shell; the status
   bar counts words/chars and the tab strip checks dirty state each frame; save
   re-reads the file, writes atomically, and refreshes any open task/link index.
4. **Opening notes** — background `Vault::read_note`, a Markdown `EditorState`, and a
   `TextView` preview only when the tab is in reading mode.
5. **Pane data** — Tasks/Agenda/Projects query the SQLite index in the background;
   search and backlinks use the same persistent index; calendar loads `.ics` files.
6. **Index maintenance** — `Index::rebuild` (parse + two FTS5 tables),
   `Index::rescan` (stat + changed only) and `Index::sync_paths` (watcher events).

## Metrics summary

| Metric | Baseline (Run 1) | Previous run | Current | Total change |
|---|---:|---:|---:|---:|
| Task pane frame, 10,000 tasks (test profile) | 1475.15 ms | — | 11.83 ms | −99.2% (125×) |
| Task + project pane data, 5,000 notes / 10,000 tasks (release) | 928.6 ms | — | 29.8 ms | −96.8% (31×) |
| Active-note status/dirty work, 100 KB (release microbench) | 133.4 µs/frame | — | 118.3 µs/frame | −11% |
| Active-note status/dirty work, 1 MB (release microbench) | 2216.3 µs/frame | — | 1251.0 µs/frame | −44% |
| Task rows built per frame, 10,000 tasks | 10,000 | — | ~18 visible | −99.8% |

The 100 KB/1 MB rows model the per-frame work for one active tab: the status bar word
and char counts, the caret line/column, and the status-bar plus tab-strip dirty
checks. Each additional open tab removes one more full-buffer pass.

## Optimizations applied

### PERF-001 — load task and project panes from the shared index

- **Run:** 1. **Area:** Tasks/Agenda/Projects data load.
- **What:** `load_tasks` and `load_projects` now open the app's persistent index and
  call `rescan` (stat each note, parse only what changed) instead of building a
  throwaway in-memory index and re-parsing every note. No index path (tests) keeps
  the in-memory rebuild as a fallback.
- **Why it works:** a full rebuild re-parses the vault and writes both FTS5 tables.
  The persistent index is the same one search uses, and `rescan` skips every note
  whose size and mtime still match. Opening Projects also requested tasks, so the
  old path paid the rebuild twice.
- **Files:** `app-ui/src/shell/panes.rs`.
- **Measured:** 928.6 ms → 29.8 ms for the task query plus project query on 5,000
  notes / 10,000 tasks (release, medians of 5).
- **Commit:** `b3f4ad9`.

### PERF-002 — compare the editor rope in place; O(1) chars and caret

- **Run:** 1. **Area:** typing frame, status bar and tab strip.
- **What:** `NoteView::is_dirty` compares the editor's `Rope` directly with the
  loaded bytes instead of calling `value()` (which materializes the whole buffer).
  The status bar reads `Rope::len_chars()` (O(1)) for the char count and
  `EditorState::cursor_position()` for line/column instead of scanning the prefix.
  Word count still materializes once because `split_whitespace` over a contiguous
  string is faster than walking rope chunks.
- **Why it works:** the old frame made four full-buffer passes for the active tab
  (status counts, caret, status dirty, tab dirty). The new frame makes one
  (the word split) and uses logarithmic rope lookups for the rest.
- **Files:** `app-ui/src/shell/mod.rs`, `app-ui/src/shell/status_bar.rs`.
- **Measured (microbench of the exact operations):** 100 KB 133.4 → 118.3 µs/frame;
  1 MB 2216.3 → 1251.0 µs/frame. The remaining cost is the word count.
- **Commit:** `1fb5139`.

### PERF-003 — virtualize the task pane

- **Run:** 1. **Area:** Tasks pane rendering.
- **What:** the task list uses `v_virtual_list` like the Notes tree, so only the rows
  in view are built; the row height uses the same grid as the tree. A regression
  test renders 400 task rows and asserts the last row is not built.
- **Why it works:** the old list built every task row (label, icon-free row,
  listeners and context menu) on every frame. A large vault turned every keystroke
  into thousands of element builds.
- **Files:** `app-ui/src/shell/sidebar.rs`, `app-ui/src/shell/mod.rs`,
  `app-ui/src/shell/rows.rs`, `app-ui/src/shell/tests.rs`.
- **Measured:** 1475.15 ms → 11.83 ms per frame at 10,000 task rows (test profile,
  100 frames). Rows built per frame: 10,000 → about 18.
- **Commit:** `bd72421`.

## Tried and rejected

| Idea | Run | Why not |
|---|---:|---|
| Count words by walking `Rope::chars()` or chunks | 1 | Chunk/char walking measured 1180 µs vs 1003 µs for `to_string().split_whitespace()` on 1 MB; the rope traversal is slower. |
| Cache word/char counts keyed by text length | 1 | A same-length edit keeps the key and returns a stale count; correctness over a few microseconds. |
| Dirty flag fed by `InputEvent::Change` | 1 | Changes undo-to-clean semantics; M8-008 assigned that coordination to M8-002. The allocation-free rope compare keeps today's semantics. |
| Cache the task list's `Rc<Vec<Size>>` between frames | 1 | Building 10,000 sizes per frame stayed inside the 11.8 ms total; extra state is not justified yet. |
| Parallelize the parse phase of `Index::rebuild` | prior (M8-008) | The parse phase was 308 ms of a 2,212 ms rebuild; the ceiling is too low for the complexity. |

## Backlog

- **Incremental word count** from `InputEditsEvent` (the editor already emits the
  changed byte ranges). Expected to remove most of the remaining ~1 ms/frame on a
  1 MB note; medium risk because counts must stay exact across multi-edit events.
- **Virtualize the Agenda pane.** It still builds every open task row and group
  header per frame; needs a flattened row model like the Notes tree.
- **Seed or refresh the persistent index once at startup** so the first Tasks/Projects
  open does not pay the cold rebuild. Move it to a background task after the window
  is visible.
- **Keep one `Index` handle on the shell** instead of opening SQLite per search and
  backlink query. Opening is cheap today; re-check if queries get faster.
- **Virtualize project dashboard cards/board columns** if large projects become
  common; same flatten-and-virtualize pattern.
- **Remove per-key allocations** in `move_selection`/`visible_task_indices` (a
  10,000-element `Vec<usize>` per arrow key). Tens of microseconds today.
- **Cache tab labels** per tab-list change; `tab_labels` rebuilds two maps per frame
  and only matters with many tabs.

## Run log

### Run 1 — 2026-12-09

- **Starting state:** `main` at `969f325`; no `PERFORMANCE.md`.
- **Baseline measured:** task pane 1475 ms/frame at 10,000 tasks; task/project data
  928.6 ms on 5,000 notes; status/dirty 133.4 µs (100 KB) and 2216.3 µs (1 MB) per
  frame. The persistent-index rescan was 29.8 ms on the same vault.
- **Applied:** PERF-001, PERF-002, PERF-003.
- **Skipped as already applied:** single vault walk, `read_note_with_metadata`,
  SQLite statement cache, mtime/size rescan skip, Notes tree virtualization, lazy
  Markdown preview (all M8-008/M8-009).
- **Verification:** `nix develop -c ./scripts/check.sh` green; `cargo test -p app-ui
  --lib` 143 passed; the new render test and the existing task/agenda keyboard,
  toggle and project tests pass. X11 run against the 5,000-note vault showed
  `10000 tasks` in the status bar with only the visible task rows rendered.
- **Why stop:** the three largest measured costs are addressed. The remaining items
  are below ~2% for a typical vault or change behavior (incremental word count,
  dirty flag), so they belong in the backlog with a fresh measurement next run.
