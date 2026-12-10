---
id: M10-002b
title: Use as project and Move to folder
phase: M10
status: done
depends_on: [M10-001, M10-002a]
branch: task/M10-002b-folder-actions
---

## Goal

The Notes tree can turn an existing folder into a project and move a note or folder
into another folder. Use as project creates `_project.md` in place and opens the page;
Move to folder reuses the rename path, keeps the entry's name, refuses a folder moving
into itself and never rewrites wikilinks. The palette mirrors both for keyboard users.

## Context

- M10-002a rebuilt the page but split the two tree actions out so each change stays one
  session.
- `Vault::rename` already refuses an existing target and keeps findings atomic; the
  rename flow already remaps tabs, folds and the open project path.
- `app_projects::create` already refuses an existing marker, a nested folder and an
  invalid name.

## Scope

In: `app-ui/src/shell/{mod,projects,palette,tree,tests}.rs`, this task file.

Out: the repo picker and frontmatter writer (M10-003), task metadata deletion (M10-004),
Tasks-pane grouping and due dates (M10-005), docs and release note (M10-006).

## Acceptance criteria

- [x] An existing folder has **Use as project** in its context menu; it creates
      `_project.md` in place, moves no notes, and opens the project page.
- [x] The palette has a one-line **Use folder as project** prompt; an unknown folder,
      an existing marker and a folder inside a project report the error in the prompt
      footer and write nothing.
- [x] A note and a folder row have **Move to folder…**; one prompt takes an existing
      vault-relative folder path, empty for the vault root, and keeps the entry's name.
- [x] Moving a folder into itself or a descendant is refused; a colliding target reports
      the existing error and changes no file.
- [x] A move remaps open tabs, folded folders and the open project page exactly like a
      rename; moving `_project.md` out ends the project.
- [x] Tests cover use-as-project, a valid move, a refused self-move, a collision and the
      project remap; `cargo test -p app-ui --lib` and `./scripts/check.sh` pass.
- [x] UI evidence is recorded.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M10-002b-folder-actions`, cut from M10-002a's noted
  split. The folder menu gains **Use as project** (hidden when the folder is already a
  project or inside one) and both row menus gain **Move to folder…**; the palette gains
  **Use folder as project**.
- 2026-12-10 agent: `use_folder_as_project` requires an existing folder, calls
  `app_projects::create` and opens the page; `move_entry` validates the destination,
  refuses a folder moving into itself, calls `Vault::rename`, then remaps tabs, folds
  and the open project through the shared `remap_entry_paths`.
- 2026-12-10 agent: `cargo test -p app-ui --lib`: 205 passed (use-as-project, move,
  self-move, collision, project follow and the palette prompt).
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/sic-m10b-vault`; the folder
  context menu showed `New note…`, `New folder…`, `Use as project`, `Rename…`,
  `Move to folder…`, `Reveal in file manager`, `Move to trash`; choosing Use as project
  created `Archive/_project.md` and opened the `Archive` page with New note, New task,
  no repository, no tasks and no notes. Screenshots:
  `/tmp/opencode/sic-m10b-menu2.png`, `/tmp/opencode/sic-m10b-page.png`.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. A folder can become a project in place from its context menu or the palette path
prompt, and notes and folders can move to another folder without changing their name.
The move reuses `Vault::rename`, refuses a folder moving into itself or a descendant,
keeps a colliding target untouched, and remaps open tabs, folded folders and the open
project page. Wikilinks are not rewritten, same as Rename. Verification: 205 app-ui
tests pass, the full check is green, and the X11 screenshots above record the menu and
the page opened by Use as project.
