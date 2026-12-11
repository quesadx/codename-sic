---
id: M9-003
title: Live editor core
phase: M9
status: doing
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

- [ ] Note tabs render Live Preview while typing; the caret's construct shows its
      Markdown and renders again when the caret leaves.
- [ ] Live vs Source uses one buffer and preserves caret/undo; `f5` reading returns to
      the previous editing mode; modes are per tab.
- [ ] Save, dirty, conflict, reload/overwrite, quit and tab switching keep the existing
      data-safety contract.
- [ ] A 100 KB note meets the spike's typing gate in the real app and the caret stays
      visible while typing.
- [ ] The full test suite and `./scripts/check.sh` pass; UI evidence is recorded.
- [ ] No provider/plugin scope leaks into this task.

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

## Result

Not started.
