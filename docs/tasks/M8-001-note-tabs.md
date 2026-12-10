---
id: M8-001
title: Note tabs and replace flow
phase: M8
status: done
depends_on: []
branch: task/M8-001-note-tabs
---

## Goal

Give the shell multiple note tabs with Obsidian-style opening: a plain open replaces the
active tab's file, a modifier or `ctrl-shift-enter` opens a new tab, and every tab keeps
its own editor, undo, caret, scroll, dirty state and mode. Replacing a dirty tab asks
Save / Discard / Cancel. This task does not change the note editor itself.

## Context

- `app-ui/src/shell.rs` holds a single `Shell.note: Option<NoteView>`, one global
  `preview: bool`, one `load_id`, and an `is_dirty` that reads the open editor. Note
  entry points (`select`, `load_selected`, `new_note`, `open_link`, `open_backlink`,
  `open_task`, `open_project_note`, `open_project_task`, the palette and search) all
  assume one open note.
- `select` refuses while the buffer is dirty (`UNSAVED_SWITCH`). Tabs replace that rule
  for tab switching and note replacement; a dirty *replace* is guarded by the prompt in
  this task, and a dirty *close* is guarded by M8-002.
- `NoteView` owns `path`, `NoteBody` (`NoteContent` plus the `TextareaState` entity),
  `conflict` and `message`; `VaultView.selected` is the sidebar selection. `NoteView` is
  the natural tab payload; `VaultView.selected` becomes selection/highlight only.
- `gpui-component 0.11` already provides `gpui_kit::component::tab::{Tab, TabBar}`:
  `Tab::prefix`/`suffix`/`aria_label`/`on_click`, and `TabBar::selected_index`,
  `menu(true)`, `max_width` and `track_scroll`. Use it instead of a custom strip. A close
  suffix must call `cx.stop_propagation()` so it does not also activate the tab.
- `ClickEvent::modifiers()` is available; ctrl-click (cmd-click on macOS) means "open in
  a new tab".
- The current `f5` preview re-creates `TextView::markdown` every frame, so scroll resets.
  Keep one `TextViewState` per tab and update it only while reading mode is visible.
- User decisions: plain open replaces the active tab; a modifier or keyboard action opens
  a new tab; a dirty active tab prompts Save / Discard / Cancel; no session persistence.
- Many existing `app-ui` tests assert the old dirty-switch refusal. Update them
  deliberately: switching to an already-open tab or opening a new tab is allowed; task
  toggles, capture and quit keep their own guards.

## Scope

In:

- Replace `Shell.note` with `tabs: Vec<NoteView>` plus `active: Option<usize>` (or a
  small `Tab` wrapper that also holds `preview`, `preview_state` and `load_id`). Every
  tab keeps its editor entity alive, so undo, caret, selection and scroll survive tab
  switches.
- Add `open_note(path, OpenMode)` with `OpenMode::Replace` and `OpenMode::NewTab`:
  - if the path is already open, activate that tab and do not reload or duplicate it;
  - `Replace` reuses the active tab when it is clean, and otherwise starts the dirty
    replace prompt;
  - `NewTab` pushes and loads a new tab;
  - a new note always uses `NewTab`.
- Route all note entry points through it. Plain click/Enter, quick switcher, search hit,
  wikilink, backlink, task and project opens use `Replace`. Ctrl-click on a row and a new
  `note::OpenInNewTab` action (`ctrl-shift-enter`) use `NewTab`. The action is
  context-sensitive: in the editor it opens the wikilink under the caret; in the Notes,
  Links, Tasks/Agenda or project panes it opens the selected row. Add the action to the
  configurable keymap list and the command palette ("Open in new tab"). Support the same
  modifier on a highlighted quick-switcher/search row; if the `Command` component cannot
  pass the modifier through, add a small palette action instead of silently dropping it.
- Dirty replace prompt: an inline banner under the active tab's header with Save /
  Discard / Cancel. Store the pending target and disposition. Save runs the normal
  hash-guarded save helper; on success the replace proceeds, on conflict/failure the
  prompt closes and the existing conflict/message banner remains with the buffer intact.
  Discard replaces without writing. Cancel clears the pending open. Only one prompt at a
  time.
- Tab strip in the content pane above the note header: built-in `TabBar` and `Tab`,
  filename label, dirty-dot prefix, close suffix, full-path `aria_label` (a tooltip only
  if the component already provides one), duplicate basenames shown as `dir/name`, overflow
  menu, selected index. Clicking a tab activates it and leaves the calendar/project
  dashboard; if the calendar event editor is open, refuse the switch until it is saved or
  cancelled.
- Clean tab close from the tab `x`; a dirty tab close is refused with a clear message in
  this task and gets the full prompt in M8-002. Closing the active clean tab selects its
  right neighbour, else its left; closing the last tab shows the empty state.
- Keep `vault.selected` in sync with the active tab, and keep arrow keys in the Notes
  pane moving selection only. Enter opens the selected note. This prevents a dirty clean
  tab from reloading its editor on every arrow press.
- Move `save_note`, `reload_note`, `overwrite_note`, `focus_editor` and `is_dirty` to the
  active tab. Add a `try_save_active` helper that returns whether the buffer is now safe,
  and reuse it for `ctrl-s` and the dirty replace prompt.
- Add `dirty_tab(path)` / `any_dirty` helpers and ship the data-safety floor with the
  tabs: `can_quit` refuses if **any** tab is dirty (a simple message here; M8-002 refines
  it), and `toggle_task`, `capture_task`, `complete_follow_ups` and every other
  write-through path check the tab for that path, not only the active tab. A background
  dirty tab must never be overwritten or dropped by a write aimed at its file.
- Per-tab reading mode: keep `preview: bool` and a `TextViewState` with each tab; `f5`
  toggles the active tab only. Sync the state from the editor when entering reading mode
  or while it is visible. Keep the mode pill and header behavior per tab.
- Status bar: show unsaved state for the active tab (and later the count across tabs).
- Tests: replace a clean active tab; activate an already-open tab; ctrl-click and
  `ctrl-shift-enter` create tabs from the sidebar and the quick switcher/search; a
  `ctrl-shift-enter` on a wikilink opens the target in a new tab; new note creates a tab;
  dirty replace Save success, Save conflict, Discard and Cancel; arrow selection does not
  open; Enter opens; search lands the caret in an already-open tab; switching tabs
  preserves dirty text, caret, undo/redo and mode; tab strip dirty/close/overflow state;
  calendar/project tab click; any-dirty quit and background write-through refusal. Update
  existing dirty-switch tests to the new intent.

Out:

- Dirty close prompt, the full quit/close message set, reload lifecycle and
  background-tab UX (M8-002).
- Session persistence, drag-reorder, pinned tabs, splits, save-all, tab history.
- Replacing the note editor with zorite or any other live-preview engine (M9).

## Acceptance criteria

- [x] A plain open replaces a clean active tab, activates an already-open target, never
      duplicates a path, and keeps tab order stable.
- [x] Ctrl-click and `ctrl-shift-enter` open a new tab, including from the open quick
      switcher/search; a new note always opens a tab.
- [x] Replacing a dirty active tab shows Save / Discard / Cancel; Save writes and
      replaces, Save conflict/failure keeps the buffer, Discard replaces without writing,
      and Cancel changes nothing.
- [x] Sidebar arrows move selection only; Enter opens/activates and focuses the editor.
- [x] Each tab keeps its text, dirty state, caret, undo/redo, reading mode and preview
      scroll across switches; `f5` affects only the active tab.
- [x] Quit refuses if any tab is dirty, and a background dirty tab is never overwritten by
      a task toggle, capture or follow-up completion.
- [x] The tab strip labels files and dirty state, exposes full paths to accessibility,
      handles duplicate basenames and overflow, and closes clean tabs to the right
      neighbour (else left, else empty).
- [x] Calendar and project dashboards do not leave a stale selected tab; clicking a tab
      returns to notes and refuses while a calendar event draft is open.
- [x] `./scripts/check.sh` passes and the UI evidence is recorded.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m8-001-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m8-001-vault
nix develop -c ./scripts/check.sh
```

Record: two tabs open, replace/new-tab, the dirty prompt branches, a tab switch that
keeps a dirty buffer, the tab strip state and the X11 screenshot paths.

## Log

- 2026-12-08 agent: cut as the first post-v1 task. Decisions from planning: replace the
  active tab on a plain open; ctrl-click / `ctrl-shift-enter` opens a new tab; a dirty
  replace prompts Save / Discard / Cancel; no session persistence. This task also ships
  the any-dirty quit/write-through safety floor; M8-002 covers dirty close, the full
  quit/reload UX and background-tab tests.
- 2026-12-08 agent: implemented `tabs`/`active` on the shell with a per-tab editor,
  preview flag, `TextViewState` and load generation. Added `OpenMode`, `open_note`,
  `activate_tab`, clean-close neighbour rules, the built-in `TabBar`, the save/discard/
  cancel banner and the any-dirty/write-through guards. Routed every note entry point
  through `open_note`; added `note::OpenInNewTab` (`ctrl-shift-enter`, also in
  `CONFIGURABLE_ACTIONS` and the command palette) plus ctrl-click on note rows. Arrow
  keys now move selection only; Enter opens. Tests: 111 `app-ui` tests pass, including
  replace/activation, ctrl-click, ctrl-shift-enter from sidebar and search, new-note tab,
  dirty Save/Discard/Cancel and save conflict, caret/mode/undo preservation, tab switch
  with a dirty background tab, close neighbours, duplicate labels, search into an open
  tab, dashboard tab clicks, any-dirty quit and background task writes.
- 2026-12-08 agent: `nix develop -c ./scripts/check.sh` green (`all checks passed`).
  A later run caught crates.io yanking `serde 1.0.229` (release yanked at 22:55 UTC,
  after the green run); with user approval the lockfile moved to `serde 1.0.230` /
  `serde_core` / `serde_derive` only (`cargo update -p serde --precise 1.0.230`), and
  the re-run is green. X11 UI run (`env -u WAYLAND_DISPLAY`, vault `/tmp/opencode/sic-m8-001-vault`, config
  `/tmp/opencode/sic-m8-001-config`): screenshot evidence
  `/tmp/opencode/sic-m8-001-two-tabs-new.png` (two tabs),
  `/tmp/opencode/sic-m8-001-prompt-new.png` (dirty replace banner),
  `/tmp/opencode/sic-m8-001-saved.png` (Save wrote gamma and opened the target),
  `/tmp/opencode/sic-m8-001-discard-new.png` (Discard left alpha.md untouched),
  `/tmp/opencode/sic-m8-001-three-tabs.png` and
  `/tmp/opencode/sic-m8-001-dirty-tab-preserved.png` (three tabs, dirty background tab
  restored with its buffer), `/tmp/opencode/sic-m8-001-quit-refused.png` (any-dirty
  quit refusal). The app stayed responsive; the only log noise was the known fontdb
  metadata warnings.
- 2026-12-09: M8-002 supersedes the intermediate refusals: a dirty close and any-dirty
  quit now open a Save / Discard / Cancel dialog, and reload keeps dirty tabs instead
  of refusing. See [M8-002](M8-002-tab-safety.md).
- 2026-12-08 audit: hardened the first pass after review. Opening a tab now dismisses
  a stale replace prompt and a caret aimed at another note; the prompt and tab controls
  are real Buttons with names, the prompt states both paths and clears the previous
  inline message, closing a background tab leaves editor focus alone, the strip reveals
  the active tab and caps width in rem, duplicate labels use `dir/name`, and the note
  header no longer mimics a second active tab. Search into a background-loaded note
  keeps its pending caret. 112 `app-ui` tests pass; `./scripts/check.sh` green. UI
  evidence: `/tmp/opencode/sic-audit-two-tabs.png`,
  `/tmp/opencode/sic-audit-final-prompt.png`,
  `/tmp/opencode/sic-audit-final-cancel2.png`.
- 2026-12-08 audit: second hardening pass. Tab close/dirty controls now use path-based
  IDs, labels fall back to the full path when two `dir/name` labels still collide, and a
  search caret survives the dirty replace prompt (cleared on cancel or save failure,
  including when the target tab closes). Focus no longer moves into a hidden editor
  behind a dashboard or out of the palette or calendar editor; quit and reload reveal
  the dirty tab from a dashboard, and a refused quit closes the palette first. 115
  `app-ui` tests pass; `./scripts/check.sh` green. X11 evidence:
  `/tmp/opencode/sic-audit2-start.png`, `/tmp/opencode/sic-audit2-two-tabs.png`,
  `/tmp/opencode/sic-audit2-quit.png` (dirty quit refusal),
  `/tmp/opencode/sic-audit2-quit-from-palette.png` (palette closes, refusal shows).

## Result

Done. The shell now keeps multiple note tabs with independent editor, undo, caret,
mode and preview scroll. Plain opens replace the clean active tab or activate an open
note; ctrl-click, `ctrl-shift-enter` and the palette command open a tab; new notes and
new wikilink targets always open one. A dirty replace asks Save / Discard / Cancel and
never writes or drops the buffer implicitly. Quit asks Save / Discard / Cancel for any
dirty tab, and task, capture and follow-up writes refuse a dirty tab for their path
even when it is not
active. Clean close selects the right neighbour, else left, else the empty state; the
dirty-close refusal was replaced by M8-002's dialog. Reload notes keeps open tabs and
was changed by M8-002 to keep dirty buffers too. Follow-up: M8-002 owns the dirty close
prompt, the full quit/reload UX and late-load/background-tab hardening.
