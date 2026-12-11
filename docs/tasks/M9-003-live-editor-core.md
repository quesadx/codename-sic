---
id: M9-003
title: Live editor core
phase: M9
status: done
depends_on: [M9-002]
branch: task/M9-003-live-editor-core
---

## Goal

Replace the note `TextareaState` with `zorite-editor` so the note tabs can edit in true
Live Preview: Markdown renders while typing and the construct under the caret reveals
its source. Save, dirty, conflict, undo and tab switching keep their current contracts.
Link routing, large-file scroll polish and accessibility hardening are M9-004.

## Context

- M8 adds the tab model; each tab keeps its editor entity alive.
- Zorite `EditorState` is a GPUI entity that renders itself and auto-grows; the host
  owns the outer scroll container. Its public API includes `with_text`, `text`/`value`,
  `set_text`, `cursor`, `set_cursor`, `focus`, `caret_screen_bounds`, `set_markdown_style`,
  `clear_markdown_style`, `bind_keys`, and `EditorEvent::Changed`.
- Zorite's Live mode hides markers and reveals the caret's construct; headings use
  variable line heights and tasks/tables/code render as styled content. Source mode is
  the same buffer with the style cleared, so caret and undo survive the toggle.
- The reading view stays the existing `TextView` state per tab. `f5` keeps its
  edit ↔ reading meaning; the editing side becomes Live instead of raw. Source mode is a
  separate command/toggle.
- The save contract is unchanged: `ctrl-s` writes the buffer through `Vault::write_note`
  after the hash guard; external conflicts keep Reload/Overwrite; dirty tabs are never
  overwritten by opening another note.

## Scope

In:

- Replace the note editor entity with `zorite_editor::EditorState` per tab. Keep
  `TextareaState` for forms and prompts; do not change the calendar editor, palette or
  task/capture inputs.
- Load with `EditorState::new(window, cx).with_text(text)` or `set_text`; subscribe to
  `EditorEvent::Changed` and notify the shell. Dirty is the editor text versus the loaded
  text. Save, reload, overwrite, conflict and quit use the same rules as today.
- Install a `SyntaxStyle` derived from the app theme (foreground, muted, accent, border,
  code/heading/link colors and fonts). Live is the default editing mode.
- Source mode: `clear_markdown_style` on the same editor, with a View-menu/command-palette
  action and a configurable keymap entry. Toggling Live/Source preserves the buffer,
  caret and undo. `f5` toggles Reading; returning returns to the previous editing mode.
- Mode is per tab. The header mode pill shows Live / Source / Reading. The reading view
  keeps its per-tab `TextViewState` and scroll.
- Host scrolling: wrap the auto-growing editor in a scroll container, track a
  `ScrollHandle` per tab, and bring the caret into view after a change or selection move
  using `caret_screen_bounds`. Basic scrolling is in this task; large-file polish and
  edge cases are M9-004.
- Key bindings: call `zorite_editor::bind_keys(cx)` once at startup. Confirm the app's
  `ctrl-s`, `ctrl-w`, `ctrl-tab`, `f5`, `ctrl-enter` and palette keys still resolve from
  inside the editor. Document zorite's new `ctrl-b/i/u/e` and `ctrl-shift-x/h` formatting
  keys.
- Task checkboxes inside the Live editor edit the buffer and mark it dirty; saving stays
  explicit. The Tasks pane keeps refusing a dirty tab for that path.
- Tests: load/edit/dirty/save with the zorite state, save conflict, reload/overwrite,
  tab switch retaining text/caret/undo, Live/Source/Reading mode transitions, task
  checkbox dirty/save, and the existing save-contract tests adapted. Visual UI evidence
  for rendered headings/emphasis/links/tasks/tables and reveal-on-caret.
- Record any API friction or missing behavior against M9-004, not by expanding this
  task's scope.

Out:

- Link routing (`OpenWikiLink`/`OpenLink`), large-file scroll polish, accessibility/IME
  matrices and per-tab reading polish (M9-004).
- Images, math, Mermaid, transclusions, property panels, spell-check and custom themes.
- Tab persistence, splits, drag-reorder and save-all.

## Acceptance criteria

- [x] Note tabs render Live Preview while typing; the caret's construct shows its
      Markdown and renders again when the caret leaves. Evidence:
      `/tmp/opencode/sic-m9-003-live-rendering.png` (heading marker under the caret) and
      `/tmp/opencode/sic-m9-003-live-heading-hidden.png` (marker hidden after Down).
- [x] Live vs Source uses one buffer and preserves caret/undo; `f5` reading returns to
      the previous editing mode; modes are per tab. Tests:
      `source_mode_toggles_the_same_buffer_and_f5_returns_to_it`,
      `live_and_source_modes_are_per_tab`; screenshots `sic-m9-003-source.png`,
      `sic-m9-003-reading.png`, `sic-m9-003-source-return.png`.
- [x] Save, dirty, conflict, reload/overwrite, quit and tab switching keep the existing
      data-safety contract. The adapted suite includes `save_writes...`,
      `external_change...`, `quit_dialog_cancels_discards_and_saves_all_dirty_tabs`,
      `switching_with_unsaved_text_prompts_and_saves`,
      `tab_switch_preserves_dirty_text_caret_and_mode` and
      `a_live_task_checkbox_dirties_the_buffer_and_saves_on_request`.
- [x] A 100 KB note meets the spike's typing gate in the real app and the caret stays
      visible while typing. 115 KB note, 45 keystrokes at the end: p50 11.0 ms, p95
      19.7 ms, worst 20.2 ms (method: release build under X11, `xdotool type --delay 60`,
      timestamp on `EditorEvent::Changed`, read by a canvas painted after the editor in
      the same frame; the temporary probe was reverted). Screenshot
      `sic-m9-003-large-typed.png`.
- [x] The full test suite and `./scripts/check.sh` pass; UI evidence is recorded.
- [x] No provider/plugin scope leaks into this task. Only `zorite-editor` and its normal
      MIT dependencies were added; images/math/Mermaid/transclusion providers stay off.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m9-003-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m9-003-vault
nix develop -c ./scripts/check.sh
```

Record Live rendering, reveal-on-caret, Source toggle, `f5` reading, save/conflict,
undo across a tab switch and the 100 KB latency result.

## Log

- 2026-12-08 agent: cut as the core editor integration. Blocked until M9-001 passes and
  M9-002 lands the pins. It keeps the M8 tab model and the save contract.
- 2026-12-10 agent: swapped the per-tab note `TextareaState` for zorite `EditorState`.
  The host owns the outer scroll and caret reveal; dirty and word count settle from the
  buffer on each painted frame because the harness key path (backspace, undo) reaches
  the buffer without emitting `EditorEvent::Changed`. Live is per tab, Source clears
  the Markdown style, and `f5` returns to the previous editing mode. API notes for
  M9-004: zorite's `with_text`/`set_text` normalizes `$$` fences, so a math note saved
  after opening can be rewritten in normalized form; there is no public selection-range
  accessor (tests use `cursor`); link events (`OpenLink`/`OpenWikiLink`) are ignored
  until M9-004 routes them.
- 2026-12-10 agent: ran the release app under X11 against a live vault. Live Preview
  rendered headings, emphasis, inline code, link, wikilink, tag, tasks, alert, table
  and code; the heading marker revealed under the caret and hid on the next line.
  Source showed the same 296-character buffer raw and `f5` returned to Source. Typed 45
  characters at the end of the 115 KB note (p95 19.7 ms) and saved it with `ctrl-s`;
  the unsaved dot cleared.

## Result

Done. Note tabs now use `zorite-editor =0.11.13` per tab. The host wraps the
auto-growing editor in a per-tab scroll container, reveals the caret from
`caret_screen_bounds`, and keeps Live/Source/Reading as per-tab state (`f5` reading
returns to the editing mode it left). Source uses `clear_markdown_style` on the same
buffer, so text, caret and undo survive; the mode is in the command palette
("Toggle source mode") and the configurable `note::ToggleSource` (`ctrl-shift-m`).
The Markdown palette derives from the app theme and is reinstalled on a theme toggle.
Dirty, word count and char count settle from the buffer on each painted frame, which
also covers key paths that reach the buffer without a `Changed` event.

Verification: `cargo test -p app-ui` (243 passed), `./scripts/check.sh` green on this
branch. 100 KB typing: 45 samples at the end of a 115 KB note, p50 11.0 ms, p95
19.7 ms, worst 20.2 ms; the 50 ms gate holds. Screenshots:
`/tmp/opencode/sic-m9-003-live-rendering.png`,
`sic-m9-003-live-heading-hidden.png`, `sic-m9-003-source.png`,
`sic-m9-003-reading.png`, `sic-m9-003-source-return.png`,
`sic-m9-003-large-typed.png`, `sic-m9-003-large-saved.png` (untracked).

Known limits for M9-004: zorite with_text/set_text normalizes `$$` fences, so a math
note can be rewritten in normalized form on save; link events are ignored; no public
selection-range accessor; the test harness key path for backspace/undo changes the
buffer without `EditorEvent::Changed`. No new decision is needed; D-0035 already covers
this path. M9-004 is the next task.
