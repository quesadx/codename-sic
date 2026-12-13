---
id: M21-003
title: Paste an image into a note
phase: M21
status: done
depends_on: []
branch: task/M21-003-image-paste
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

- [x] An existing `![](attachments/x.png)` shows inline.
- [x] Ctrl-V with an image on the clipboard writes `attachments/<name>.png` and inserts
      the embed; a name collision gets a new name.
- [x] A lecture note with a pasted screenshot survives a restart and a `git pull`: the
      image is a plain file under `attachments/` and the note holds a relative embed.

## Log

- 2026-12-13 agent: filed from the student-fit plan; deferred as the plan's first cut.
- 2026-12-13 agent: no new dependency (D-0053 withdrawn): `gpui::Image::to_image_data`
  decodes. Provider and paste live in `app-ui/src/shell/images.rs`.

## Result

Done. The provider resolves `src` next to the note, then from the vault root; it refuses
remote, absolute and `..` references and symlinks out of the vault, skips files over 8 MB,
and caches each result (misses too; `shortcut:` in the code). The first paint of a note
decodes its images on the UI thread. Paste is `zorite_editor::Paste` bubbling to the shell
(the editor declines a clipboard with no text), writes `attachments/pasted-<time>[-n].<ext>`
in the background with `create_note_bytes` (no overwrite), then embeds at the caret. PNG,
JPEG, GIF and WebP only. Tests: `only_local_files_inside_the_vault_resolve`,
`a_pasted_name_never_overwrites`, `a_png_under_the_vault_decodes_and_is_cached`,
`pasting_an_image_saves_an_attachment_and_embeds_it`. Not covered: the image painting
inline (no Xephyr walk) and a restart/`git pull` round trip beyond the file being plain.
