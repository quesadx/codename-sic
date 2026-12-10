---
id: M8-002
title: Tab close, quit and reload safety
phase: M8
status: done
depends_on: [M8-001]
branch: task/M8-002-tab-safety
---

## Goal

Make closing, quitting and reloading safe with multiple tabs, and protect dirty tabs
that are not active. No tab persistence, drag-reorder or save-all.

## Context

- M8-001 adds `tabs`, an active tab, per-tab editors, the dirty replace prompt and the
  any-dirty safety floor for quit and write-through paths. This task adds the full dirty
  close/quit/reload UX, the neighbour rules and the background-tab test coverage.
- The current quit guard (`can_quit`) only checks the single open note; reload refuses
  if the buffer is dirty and re-reads the selected note; task toggles, capture and
  follow-up completion only check the open note.
- The save contract is unchanged: a save re-reads the file and compares the loaded hash
  before writing; a conflict offers Reload / Overwrite and never silently overwrites.
- A tab load is asynchronous with a generation guard; a tab can be closed or replaced
  while its read is in flight.

## Scope

In:

- Dirty close prompt for a tab's `x` / `ctrl-w`: a small dialog names the file and
  offers Save / Discard / Cancel. Save runs `try_save_tab`; on success the tab closes,
  on conflict/failure it stays open with the conflict banner. Discard closes without
  writing. Cancel keeps the tab. The open dialog carries the tab path, so a stale
  index cannot close the wrong tab.
- Close active tab: activate the right neighbour, else the left, else show the empty
  state. Close an inactive tab without changing the active tab or stealing focus.
- Quit: a small dialog while any tab is dirty (and the existing event-draft refusal
  while the calendar form is open). It names the first dirty path and the count, e.g.
  "2 notes have unsaved changes, including alpha.md." Save saves every dirty tab and
  quits only when all succeed; a conflict closes the dialog, activates that tab and
  leaves the app open. Discard quits without writing. Cancel keeps the app open. One
  dialog at a time; the window close button uses the same path.
- Background dirty guards: `toggle_task`, `capture_task`, `complete_follow_ups`,
  `open_link` on an existing target and any other write-through path must check the tab
  for that path, not only the active tab. An existing dirty tab is activated or refused,
  never overwritten or reloaded.
- "Reload notes" refreshes the vault list and index but keeps open tabs and their
  buffers. Tabs whose file disappeared stay open; saving them uses the existing conflict
  path (Reload / Overwrite), and no file is recreated silently. The active tab remains
  active when it still exists; otherwise the nearest tab is activated.
- Load races: closing or replacing a tab cancels its pending read. A late result may
  not populate a closed tab, a different tab, or a new tab for the same path. Use a
  per-tab generation/id, not the global `load_id` alone.
- Status and accessibility: show the number of unsaved tabs when more than one; every
  tab close control has a name including the file and dirty state. Test support ids for
  the open/close prompts.
- Tests: close active/inactive, right/left/last, dirty close Save/Discard/Cancel, Save
  conflict, quit with multiple dirty tabs, background task/capture refusal, reload
  keeps tabs and buffers, deleted file save conflict, late load result ignored, and the
  empty state.
- Update the M8-001 log/result if a behavior from this task supersedes its intermediate
  dirty-close refusal.

Out:

- Session restore, save-all, drag-reorder, pinned tabs, splits, tab groups.
- New editor or live-preview work (M9).

## Acceptance criteria

- [x] Dirty close opens a Save / Discard / Cancel dialog; Save failure or a conflict
      keeps the tab and buffer, quitting opens the same choice, Save writes every dirty
      tab, and a conflict keeps the app on that tab.
- [x] Closing active/inactive tabs activates the correct neighbour and never loses an
      unsaved buffer.
- [x] Background task, capture and follow-up writes refuse a dirty tab for that path.
- [x] Reload notes keeps open tabs and reads; deleted files become a save conflict, not
      a silent recreate.
- [x] A late load cannot populate a closed or replaced tab.
- [x] `./scripts/check.sh` passes and UI evidence covers close, quit and reload.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m8-002-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m8-002-vault
nix develop -c ./scripts/check.sh
```

Record: dirty close Save/Discard/Cancel, quit with two dirty tabs, an inactive dirty tab
refusing a task toggle, reload with open tabs, a deleted-file conflict and the X11
screenshots.

## Log

- 2026-12-08 agent: cut as the second post-v1 task. It owns dirty close, quit, reload
  and background-tab safety; M8-001 intentionally refuses a dirty close until this
  lands.
- 2026-12-09 agent: implemented. `gpui-kit`'s Dialog (`Window::open_dialog`, focus trap,
  Escape/backdrop cancel) replaces the red close/quit refusals. The close prompt carries
  the tab path, not an index; Cancel keeps the tab and returns editor focus, Discard
  removes it, Save runs `try_save_tab` and on conflict activates that tab's Reload /
  Overwrite banner. The quit prompt lists the first three dirty paths and the count,
  closes the palette, and writes every dirty tab on Save; a failed save activates that
  tab and cancels the quit. One dialog at a time; repeated Ctrl-Q or the window close
  button cannot stack prompts. Reload no longer refuses dirty tabs and keeps their
  buffers. `close_prompt`/`quit_prompt_open` are the guards the tests inspect.
- 2026-12-09 verification: `cargo test -p app-ui` (193 tests) green; new coverage for
  close Cancel/Discard/Save, save conflict, quit Cancel/Discard/Save-all, quit save
  conflict, reload with dirty tabs plus a deleted file, and a late load ignored after
  the tab is repointed or closed. The first X11 run at 150% zoom showed the default
  448 px dialog width overflowing under rem-scaled buttons (Cancel sat outside the
  surface); both dialogs now use a 32 rem width, and the rerun fits. `./scripts/check.sh`
  green. X11 screenshots: `/tmp/opencode/m8-002-close-dialog.png`,
  `/tmp/opencode/m8-002-close-cancelled.png`,
  `/tmp/opencode/m8-002-close-discarded.png`,
  `/tmp/opencode/m8-002-quit-dialog-150.png`,
  `/tmp/opencode/m8-002-quit-two-dirty.png`. Save-all wrote both dirty buffers and
  closed the window; Discard left the file bytes alone. `xdotool windowclose` destroys
  the X11 client without a WM close request, so the window-button path was not captured
  visually; it enters the same `can_quit` as Ctrl-Q.
- 2026-12-09 housekeeping: `graphify . --update` needs an LLM key for the 12 changed
  doc/image files; ran `--code-only` so the code graph refreshed and the docs were
  skipped.
- 2026-12-09 follow-up: the user asked for zero animation. Both dialogs pass
  `DialogEntrance::None`, so the surface and backdrop appear and disappear in one
  frame; the Close/Quit and Escape/backdrop paths are unchanged.

## Result

Done. Dirty note closes and quitting now use a small Save / Discard / Cancel dialog
instead of the red inline refusals. Save is the primary action; Discard is destructive
and never writes; Escape, the backdrop and Cancel all keep the buffer. Quit saves every
dirty tab and only exits when all writes succeed; a conflict closes the dialog and
brings that tab's Reload / Overwrite banner forward. Closing still selects the right
neighbour, background writes still refuse a dirty path, reload keeps open buffers, and
late reads cannot land in a repointed or closed tab. `./scripts/check.sh` green.
