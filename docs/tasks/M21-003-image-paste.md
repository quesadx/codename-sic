---
id: M21-003
title: Paste an image into a note
phase: M21
status: todo
depends_on: []
branch:
---

## Goal

A clipboard image pasted in a note is saved under `attachments/` and shown inline, so a
lecture note can hold a slide screenshot.

## Context

Checked 2026-12-13 for the student-fit plan: the pinned `zorite-editor` already hands a
file or image clipboard to the host (`paste` calls `cx.propagate()`), and renders
`![](src)` through `EditorState::set_block_image_provider`. `app-ui` sets no provider, so
inline images do not render today. This task therefore has two halves, not one.

## Scope

In: (1) an image provider (load a vault-relative path, decode, cache the `RenderImage`);
(2) a paste handler that writes the clipboard image to `attachments/` (setting, atomic,
never overwriting) and inserts the embed. Decide first whether decoding needs a new crate
(`png`/`image`): a dependency needs a decision record and a licence check.
Out: resize, drag-drop, non-PNG clipboard formats.

## Acceptance criteria

- [ ] An existing `![](attachments/x.png)` shows inline.
- [ ] Ctrl-V with an image on the clipboard writes `attachments/<name>.png` and inserts
      the embed; a name collision gets a new name.
- [ ] A lecture note with a pasted screenshot survives a restart and a `git pull`.

## Log

- 2026-12-13 agent: filed from the student-fit plan; deferred as the plan's first cut.
