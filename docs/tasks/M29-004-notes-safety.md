---
id: M29-004
title: Notes safety, links and live editor dead ends
phase: M29
status: doing
depends_on: []
branch: "task/M29-004-notes-safety"
---

## Goal

A daily notes user never loses or duplicates work and never hits a dead end in the
editor, the tree or the links.

## Context

D-0035 (zorite live editor), D-0042 (rename rewrites links), D-0044 (zorite vendor
patches), M16-001 (external changes), M26-001. Release audit 2026-12-14.

## Scope

In:

- Live mode: the caret is never trapped at `$…$`, `$$` or `key:: value` lines (handle
  zorite's `EditMath`/`EditProperties` events, or turn those widgets off).
- Clicking a `#tag` searches the tag instead of creating `tag.md`; `#^block` refs do
  not show an error.
- A clean open tab reloads when its file changes on disk; a dirty one keeps the banner.
  Comments that promise a conflict copy match the code.
- Palette "Rename note" and "Edit project description" open their prompts.
- The tab strip's right-click menu acts on the tab that was right-clicked.
- `[[Note#Heading]]` and `[[#Heading]]` jump to the heading.
- Note names refuse `#`, `|`, `^`, `[`, `]`; a new note whose name exists says so.
- `[x](My%20Note.md)` resolves, backlinks and rewrites on rename.
- Case-only rename works on case-insensitive file systems.
- Copy: no raw `os error` or absolute paths in notices; "Reading view" everywhere; the
  no-vault hint names the right menu; the right panel's toggle names its three tabs.

Out: find-and-replace, a trash browser, keyboard navigation inside the right panel.

## Acceptance criteria

- [ ] Arrow keys and clicks move through `$x$` and `key:: value` lines in Live mode.
- [ ] A `#tag` click creates no file.
- [ ] An external edit to a clean open note shows in its tab without a prompt.
- [ ] Palette Rename note opens the rename prompt.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-core -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

## Result
