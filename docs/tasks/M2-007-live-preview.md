---
id: M2-007
title: Live-preview integration
phase: M2
status: doing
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

- [ ] Preview and raw mode switch without losing edits or dirty state.
- [ ] The preview updates from unsaved buffer changes and matches the saved bytes.
- [ ] Save and external-change behaviour from M2-005 still passes in both modes.
- [ ] New dependency (if any) is exact-pinned, licence-checked and recorded.
- [ ] `./scripts/check.sh` passes.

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

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
