---
id: M9-004
title: Live editor interactions and hardening
phase: M9
status: doing
depends_on: [M9-003]
branch: task/M9-004-live-editor-interactions
---

## Goal

Finish the Live Preview experience: links navigate, the caret stays visible in large
notes, task checkboxes behave, keyboard shortcuts do not collide, and IME, undo,
accessibility and the reading view are evidenced. No new provider or plugin work.

## Context

- M9-003 replaces the note editor with zorite and keeps the save/tab contracts.
- Zorite emits `OpenWikiLink(target)` for `[[...]]`, tags and property pills, and
  `OpenLink(src)` for standard links, bare URLs and file chips. The events carry no click
  modifiers, so "open in a new tab" remains the `ctrl-shift-enter` action on the selected
  note/sidebar item; an inline link click replaces the active tab.
- Zorite's editor is auto-grow and has no inner scrollbar. The host must track its scroll
  container and use `caret_screen_bounds` to reveal the caret.
- The existing `app-core::index::Resolver`/`open_link` path resolves wikilink targets,
  aliases, `#heading` and `^block` suffixes and creates missing notes through
  `Vault::create_note`. Reuse it; do not write a second resolver.
- The app's keymap owns `ctrl-s`, `ctrl-w`, `ctrl-tab`, `f5`, `ctrl-enter` and the
  configurable actions. Zorite binds its own `Editor`-context keys, including
  `ctrl-b/i/u/e` and `ctrl-shift-x/h`.

## Scope

In:

- Route `OpenWikiLink` through the existing resolver and note-opening path. Plain click
  replaces the active tab; an already-open target activates its tab. `OpenLink` opens
  `http(s)` externally and local `.md` links through the vault; unsupported targets show
  a clear notice.
- Keep `ctrl-enter` (OpenLink under the caret) working in Source/Live mode using the
  existing `app-core::markdown` scan and `EditorState::cursor`.
- Add/verify `ctrl-shift-enter` "open in new tab" for the selected note/link; make the
  event's lack of modifiers explicit in the result/docs.
- Scroll: keep the caret visible after typing, arrow navigation, paste, link jumps and
  mode switches; verify the first/middle/last line of a 100 KB and 400 KB note. Page
  scrolling must not jump to the top when the editor re-renders.
- Task checkboxes: clicking in Live mode edits the buffer and marks it dirty; the Tasks
  pane still refuses a dirty tab; saving writes the checkbox change atomically.
- Keymap: record every zorite binding, resolve conflicts with app actions, and update the
  keymap/palette docs if a default changes. Ensure `ctrl-s`, `ctrl-w`, `ctrl-tab`, `f5`
  and `ctrl-enter` work from inside the editor on Linux/X11 and are not swallowed by the
  `Editor` context.
- IME, undo/redo, selection, copy/cut/paste, multi-line paste and a large-note edit:
  exercise on this host where possible; note the host's missing IME. Check accesskit
  exposure for the editor and its text value. If Live mode is an accessibility regression,
  record it and keep Source as the documented fallback; do not silently ship a broken
  default.
- Reading view: retain per-tab `TextViewState`, `f5` reading, scroll/selection and source
  copy. Ensure the mode pill and header show the active tab's mode.
- UI evidence under X11 for links, tasks, scroll, keymap and accessibility output; add a
  small latency/regression check or recorded benchmark for the 100 KB target.
- Update the M9-003 log with any behavior changed here.

Out:

- Images, math, Mermaid, transclusions, property panels, spell-check providers, custom
  theme editors.
- Tab persistence, splits, drag-reorder, save-all, graph view.
- A second resolver or a second editor implementation.

## Acceptance criteria

- [ ] Wikilinks and local Markdown links navigate through the existing resolver; external
      URLs open externally; a missing target is created once; errors are visible.
- [ ] `ctrl-enter` works from Live/Source; `ctrl-shift-enter` opens the selected note in
      a new tab; the inline-link modifier limitation is documented.
- [ ] The caret stays visible across typing, navigation, paste, link jumps and mode
      switches in 100 KB and 400 KB notes.
- [ ] Task checkbox clicks dirty the buffer and save atomically; the Tasks pane refuses a
      dirty tab.
- [ ] Zorite and app keybindings coexist; the required app shortcuts work from the editor.
- [ ] IME/undo/selection/paste and accessibility evidence is recorded; Source remains the
      fallback if Live mode regresses accessibility.
- [ ] Reading view per tab and `f5` still work; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m9-004-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m9-004-vault
nix develop -c ./scripts/check.sh
```

Record link targets, created note bytes, task-checkbox save, caret/scroll positions,
keymap checks, accessibility output and screenshot paths.

## Log

- 2026-12-08 agent: cut as the interaction/hardening task after M9-003. Blocked until the
  core editor and the M9-002 pins land.
- 2026-12-10 agent: unblocked after M9-003. Carry these findings into this task:
  zorite's `with_text`/`set_text` normalizes `$$` fences, so a math note can be
  rewritten in normalized form on save; the editor has no public selection-range
  accessor; the test harness backspace/undo path changes the buffer without emitting
  `EditorEvent::Changed` (the shell settles dirty/words from the buffer each frame);
  `OpenLink`/`OpenWikiLink` are currently ignored.
- 2026-12-10 agent: started. Routes the two link events through the existing resolver,
  adds the missing `ctrl-w`/`ctrl-tab` bindings, and resets the host scroll on a tab
  replace; the rest is verification evidence.

## Result

Not started.
