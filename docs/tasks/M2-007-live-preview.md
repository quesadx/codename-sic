---
id: M2-007
title: Live-preview integration
phase: M2
status: done
depends_on: [M2-006]
branch: "task/M2-007-live-preview"
---

## Goal

Ship the preview path chosen by M2-006 without weakening the M2-005 save contract. v0.1
needs "edit and save with preview"; an Obsidian-style WYSIWYG mode is preferred only if
the spike proved it.

## Context

- M2-006 spike and its accepted ADR; stack §4.
- If the spike adopts `zorite-editor`, keep the exact pin and the raw mode fallback. If it
  rejects it, implement the named fallback: a preview that updates from the editor buffer
  and renders the same bytes that save writes.

## Scope

In:

- Add a preview/raw toggle (default mode is the spike's choice) with a visible mode
  indicator in the header or status bar.
- Preview always reflects the current buffer, dirty or saved; scroll position is kept or
  reset predictably, and the editor retains focus rules for typing.
- Keep `ctrl-s`, dirty state, external-change refusal and note switching from M2-005
  working in both modes.
- Tests: toggling keeps the buffer unchanged, preview follows an edit, and saving from
  preview mode writes the same bytes. Headless UI coverage for the toggle key.
- Record the chosen pin (if any) and toggle keybinding in the ADR/task log.

Out:

- Wiki-link navigation, embeds, callouts, maths/Mermaid, plugin hooks.
- A second editing implementation beyond what the spike selected.

## Acceptance criteria

- [x] Preview and raw mode switch without losing edits or dirty state.
- [x] The preview updates from unsaved buffer changes and matches the saved bytes.
- [x] Save and external-change behaviour from M2-005 still passes in both modes.
- [x] New dependency (if any) is exact-pinned, licence-checked and recorded.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the mode toggle, a live edit in preview, and the bytes written on save.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.
- 2026-11-25 agent: branch `task/M2-007-live-preview`; started.
- 2026-11-25 agent: D-0012's fallback shipped with no new crate or pin change.
  `Shell.preview: bool` (default raw) is toggled by `f5` / `TogglePreview`; the header
  shows `RAW · f5 preview` or `PREVIEW · f5 edit`. Preview renders the live
  `TextareaState` buffer with `gpui_component::text::TextView::markdown` (the same
  `TextView` shipped in M2-004), so it shows unsaved bytes and `ctrl-s` still writes the
  buffer through `Vault::write_note`. Toggling moves focus to the shell focus handle in
  preview (typing cannot hit a hidden buffer) and back to the editor in raw mode; the
  preview is re-created on each render, so its scroll position resets on toggle and on
  buffer changes (the predictable behaviour recorded in D-0012).
- 2026-11-25 agent: `cargo test -p app-ui` passes 21/21. New coverage:
  `f5_switches_modes_without_losing_the_buffer_or_dirty_state` (dirty buffer and mode
  label survive one round trip; editor value unchanged),
  `preview_follows_unsaved_buffer_edits` (painted preview text shows `two!`, then
  `two!?` after another raw edit), and
  `saving_from_preview_writes_the_buffer_and_still_refuses_external_changes` (ctrl-s in
  preview writes `# Alpha\n\n- one\n- two!`, clears dirty; a newer disk version is
  refused with the conflict banner and buffer kept, and Reload from preview takes the
  disk version).
- 2026-11-25 agent: real UI run. GNOME/XWayland synthetic focus became unreliable after
  the first key (same caveat as M2-002), so the app ran under `Xvfb :99` as the only
  window (`env -u WAYLAND_DISPLAY DISPLAY=:99 nix develop -c ./target/debug/app-ui
  /tmp/sic-fixture`). `Return` focused the editor, `ctrl+End` + typing ` EDITED` showed
  `● unsaved — ctrl-s to save`; `f5` switched to `PREVIEW · f5 edit` with rendered H1,
  bold/italic/inline code/link, bullets, numbered list, blockquote and rust fence plus
  the unsaved `EDITED` buffer; `ctrl+s` wrote 186 bytes matching the 186-char buffer
  (`tail` ends ` EDITED`) and cleared dirty. `printf 'EXTERNAL CHANGE\n' > alpha.md`,
  then an edit in raw + `ctrl+s` in preview showed `File changed on disk  Reload
  Overwrite`, the buffer intact and the disk file untouched; clicking `Reload` showed
  `EXTERNAL CHANGE` in preview with dirty cleared. Screenshots:
  `/tmp/sic-m2-007-xvfb-dirty-raw.png`, `/tmp/sic-m2-007-xvfb-preview.png`,
  `/tmp/sic-m2-007-xvfb-saved.png`, `/tmp/sic-m2-007-xvfb-conflict.png`,
  `/tmp/sic-m2-007-xvfb-reloaded.png`.
- 2026-11-25 agent: no workspace Cargo.toml/Cargo.lock change; the toggle uses the
  existing `gpui-kit =0.11.0` `TextView`. `./scripts/check.sh` passes (fmt, clippy,
  nextest, doctests, machete, deny, audit, dependency policy).

## Result

`f5` toggles the content pane between the M2-005 raw editor and a Markdown preview of
the live buffer, with the mode shown in the header (`RAW · f5 preview` /
`PREVIEW · f5 edit`). Preview uses
`gpui_component::text::TextView::markdown` over `TextareaState::value()`, so it always
reflects unsaved edits and saving from preview writes exactly the buffer bytes. Toggling
never touches the buffer or dirty state; focus moves to the shell in preview so keys
cannot edit a hidden buffer, and back to the editor in raw mode. `ctrl-s`, the dirty
marker, external-change refusal, Reload/Overwrite and the block-on-dirty switch rule all
still work in both modes. Scroll resets when the preview is re-created (toggle or buffer
change); that is the predictable behaviour accepted in D-0012. No dependency, pin or
save-contract change. Follow-ups: none new; M2-008 adds settings/keymap.
