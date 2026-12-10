---
id: M8-002
title: Tab close, quit and reload safety
phase: M8
status: doing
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

- [ ] Dirty close prompts Save / Discard / Cancel; Save failure or conflict keeps the
      tab and buffer, quitting refuses while any tab is dirty, and an inactive dirty tab
      is activated for the prompt with Cancel restoring the previous tab.
- [ ] Closing active/inactive tabs activates the correct neighbour and never loses an
      unsaved buffer.
- [ ] Background task, capture and follow-up writes refuse a dirty tab for that path.
- [ ] Reload notes keeps open tabs and reads; deleted files become a save conflict, not
      a silent recreate.
- [ ] A late load cannot populate a closed or replaced tab.
- [ ] `./scripts/check.sh` passes and UI evidence covers close, quit and reload.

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
- 2026-12-09 agent: started. The user asked for a small Save / Discard / Cancel dialog
  for a dirty close and for quitting, replacing the red refusal messages; quit's Save
  writes every dirty tab first. That supersedes the "keep the existing refusal
  behaviour" scope line and the activate-then-prompt wording, which only existed to
  make the old inline banner visible.

## Result

Not started.
