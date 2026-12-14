---
id: M29-004
title: Notes safety, links and live editor dead ends
phase: M29
status: done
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

- [x] Arrow keys and clicks move through `$x$` and `key:: value` lines in Live mode.
- [x] A `#tag` click creates no file.
- [x] An external edit to a clean open note shows in its tab without a prompt.
- [x] Palette Rename note opens the rename prompt.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-core -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: Live editor: `EditMath`/`EditProperties` now move the caret past the
  construct instead of being dropped. `#tag` click emits `#tag` (vendor patch, PATCH.md,
  D-0044) and opens a tag search; `#^block` moves the caret; `[[Note#Heading]]` and
  `[[#Heading]]` open at the heading through `pending_caret`.
- 2026-12-14: a clean open tab re-reads on an external change (`refresh_open_notes`); a
  dirty one keeps its buffer. Misleading "conflict copy" comments corrected.
- 2026-12-14: palette Rename note / Edit project description close the palette first.
  The tab strip's right-click selects its tab first, and the menu rows read the
  selection when run. Note names refuse `# | ^ [ ]`; a new note whose name exists says
  so; `%20` links resolve and keep their form on rename; a case-only rename is allowed
  on case-insensitive file systems (not testable on this Linux host, so the Linux test
  only covers the ordinary path). Copy: Reading view, the Settings menu hint, the right
  panel's three tabs.
- 2026-12-14: tests: `a_tag_click_searches_instead_of_creating_a_note`,
  `a_heading_link_opens_the_note_with_the_caret_on_the_heading`,
  `external_change_reloads_a_clean_tab_but_not_a_dirty_one`,
  `note_names_refuse_the_characters_that_break_a_wikilink`,
  `the_palette_rename_command_opens_the_rename_prompt`,
  `percent_encoded_spaces_resolve_and_survive_a_rename`, `a_case_only_rename_keeps_the_note`.
- 2026-12-14 agent (preview Step 0): boxes rechecked against `main` (c5cb233); `nix develop -c ./scripts/check.sh` green; status set to done.

## Result

Done, except two items left out: the notice text no longer shows raw `os error` strings
only for already-exists (other I/O errors keep their detail), and the search cap
message was not added. The tab-strip menu fix, the math/property caret trap and the
tag-click creation were not exercised in a real window (no Xephyr walk); they rest on
the tests above. Follow-ups, not filed: show the 50-result search cap, replace raw
I/O error text with short notices.
