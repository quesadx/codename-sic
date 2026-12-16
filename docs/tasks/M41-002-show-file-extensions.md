---
id: M41-002
title: Show file extensions from the View menu
phase: M41
status: done
depends_on: [M41-001]
branch: task/M41-002-show-file-extensions
---

## Goal

View gains a `Show file extensions` checkable option so the user can show the usual
`.md` and `.svg` suffixes where ksic otherwise hides them.

## Context

Layout flags persist in the vault's disposable `.ksic/workspace.json` layout file.
Filename labels previously dropped Markdown and SVG suffixes everywhere through
`display_name` ([DESIGN.md](../DESIGN.md)).

## Scope

In:

- A persisted `show_extensions` layout flag, default off, toggled by the View menu row
  `Show file extensions` and the palette command `Toggle file extensions`.
- `display_name` takes the flag; the tree, tabs, window title, Home recent notes,
  backlinks, link completion, quick switcher, templates and search paths follow it.
- Layout/unit/UI tests and docs.

Out:

- Showing extensions for folders or changing unsupported-file names (already full);
  keyboard shortcut bindings or settings.json changes.

## Acceptance criteria

- [x] View in the top bar has a `Show file extensions` checkbox that persists in the
      layout file and defaults off.
- [x] Turning it on shows `.md`/`.svg` in the Notes tree, note/drawing tabs, window
      title, Home, quick switcher, backlinks and link completion; turning it off hides
      them again. Other file extensions are unchanged.
- [x] The command palette offers `Toggle file extensions`.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

UI under Xephyr: toggle View > Show file extensions and check the tree and tab labels.

## Log

- 2026-12-16 agent: started; branch created.
- 2026-12-16 agent: added `Layout::show_extensions` (default off, persisted in the
  layout file), the View row `Show file extensions`, and the palette command
  `Toggle file extensions`. `display_name` now takes the flag for the tree, tabs,
  window title, Home recent notes, quick switcher, search paths, templates, backlinks,
  link completion and rename prefill. Tests cover the layout key, menu row, menu and
  palette toggles, persistence and filename display.
- 2026-12-16 agent: Xephyr `:106` (1200x800 window, fresh private state, vault
  `/tmp/opencode/vault-m41b`): View showed `Show file extensions` unchecked between
  `Smooth scrolling` and the separator; clicking it rewrote `show_extensions=1` in the
  layout file and the tree changed from `Lecture` / `Welcome` / `Showcase` to
  `Lecture.md` / `Welcome.md` / `Showcase.svg` (Home's Recent notes too). Opening
  `Welcome.md` showed the `.md` in its tab and window title. Screenshots
  `/tmp/opencode/m41b-viewextoff.png`, `m41b-exton.png` and `m41b-note-exton.png`.
  App and Xephyr stopped.
- 2026-12-16 agent: `nix develop -c cargo test -p app-ui` passed (430 tests, 1 ignored);
  `nix develop -c ./scripts/check.sh` passed (822 tests, 6 skipped).

## Result

View > Show file extensions persists a `show_extensions` layout flag (default off) and
shows the Markdown and SVG suffixes across the vault tree, note and drawing tabs, window
title, Home recent notes, quick switcher, search paths, templates, backlinks, link
completion and rename prefill; other file extensions stay as they are. The command
palette exposes the same toggle as `Toggle file extensions`.
