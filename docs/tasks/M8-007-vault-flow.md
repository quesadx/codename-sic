---
id: M8-007
title: Vault tree, syntax highlighting and view tabs
phase: M8
status: done
depends_on: []
branch: task/M8-007-vault-flow
---

## Goal

Make the vault feel like Obsidian from inside the app: a real folder tree you can
create, rename and remove from, a highlighted Markdown editor, and calendar/project
surfaces that open as tabs beside notes instead of replacing them silently.

No new dependency beyond one `gpui-kit` feature already in the pinned 0.11.0 line, no
stack change, no data-format change.

## Why these four together

A first-time user follows one path: open a folder, make a note, write, and look at what
is due. Each step was broken or noisy before this task:

1. The note list showed every row as `folder/name` with a muted prefix, and there was
   no way to create a folder, so the tree could only grow from outside the app.
2. Notes were plain `Textarea`s: no headings, emphasis or code colour at all.
3. Calendar and Projects replaced the content and vanished on leaving the pane, so
   they could not sit beside the note you were working from.
4. Agenda showed a task list in the sidebar and left the note in the content pane, so
   the date-centric pane had no date-centric surface.

## Scope

In: `app-ui/src/shell/**`, `app-ui/Cargo.toml` (one feature), `app-core/src/vault.rs`,
`app-core/tests/vault.rs`, `app-ui/src/lib.rs`, `docs/DESIGN.md`, `docs/PLAN.md`, this
task file. Out: folder drag/move, updating wikilinks on rename, tab reorder and
persistence, tree virtualization, M8-002 tab safety, M9 Live Preview.

## Decisions

- **syntect, not tree-sitter.** `gpui-kit` 0.11.0's `syntect` feature adds regex
  highlighting for about 200 languages in a few megabytes; the tree-sitter path needs a
  grammar per language and the marked spike (`M9-001`) for a structural editor. The
  pinned version does not change: this is a feature of the same 0.11.0 crate.
- **`Editor`, not `Textarea`, for notes.** The editor is the kit control that consumes
  the highlighter. Line numbers and folding are off so the note still reads as a page.
  The save/dirty/tab contract is unchanged: both states expose `value`, `set_value`,
  `cursor` and `set_selected_range`.
- **Folders come from disk, not from note paths.** `Vault::list_folders` lists empty
  folders too, so a folder exists the moment it is created. Folding state is stored in
  the state directory as `collapsed`, one path per line, and is not part of the vault.
- **Folders first, then notes.** Every level sorts folders before notes; the note's
  Markdown suffix is hidden in the tree. Keyboard selection walks the visible order and
  unfolds the ancestors of the row it lands on.
- **Trash is a move, never a delete.** `Vault::trash` renames the entry into `.trash/`
  inside the vault, keeping its name (with a counter on collision), like Obsidian. A
  dirty buffer refuses the action; open tabs for the entry close after it moves.
- **Context menus are not the only path.** File carries New note, New folder, Rename
  note and Move note to trash, and the Notes pane pins New note and New folder as
  toolbar buttons.
- **One view tab.** The open calendar or project stays in the tab strip while notes are
  active, and clicking it returns to that surface. Selecting the Projects or Notes pane
  shows that pane's list or note; it no longer discards the open view. Agenda shows the
  calendar surface with the task agenda beside it.

## Acceptance

- [x] Notes render with Markdown syntax highlighting; the app starts without the
      tree-sitter grammars or any new exact pin.
- [x] The Notes pane is a folder tree: folders first, `.md` hidden, 12px indent per
      level, a chevron on folders, the active note highlighted.
- [x] Clicking a folder folds it; the folded set survives a restart.
- [x] Right-click on a note: Open, Open in new tab, Rename, Reveal in file manager,
      Move to trash. On a folder: New note, New folder, Rename, Reveal, Move to trash.
      On empty space: New note, New folder.
- [x] New note/folder prompts name their target; an existing note opens instead of
      being overwritten; a bad name reports why and keeps the prompt.
- [x] Rename re-points open tabs and the tree; trash moves the entry into `.trash/`,
      closes its tabs and refuses while a buffer is dirty.
- [x] Calendar and project surfaces appear as a tab; clicking a note hides the surface
      but keeps its tab, and the tab brings it back. Agenda shows the calendar.
- [x] New project creates `Projects/<name>.md` with `type: project` frontmatter and
      opens it; the Projects pane pins a New project action.
- [x] `nix develop -c ./scripts/check.sh` green; UI evidence under X11.

## Verification

```
nix develop -c cargo nextest run -p app-core      # 18 passed (vault suite)
nix develop -c cargo nextest run -p app-ui        # 141 passed
nix develop -c ./scripts/check.sh                 # all checks passed
XDG_STATE_HOME=/tmp/sic-m8-007-state SIC_CONFIG_DIR=/tmp/sic-m8-007-config \
  env -u WAYLAND_DISPLAY ./target/debug/app-ui /tmp/sic-m8-007-vault
```

X11 evidence (ImageMagick `import`, window 4194305, 1200×660):
`/tmp/sic-007-tree.png` (tree, names only, heading colour),
`/tmp/sic-007-md.png` (bold, italic, inline code, link, nested list, Rust fence and
table), `/tmp/sic-007-menu.png` (folder context menu),
`/tmp/sic-007-cal.png` (Calendar beside the note tab),
`/tmp/sic-007-back.png` (note active, Calendar tab kept),
`/tmp/sic-007-proj2.png` (Projects empty state with New project),
`/tmp/sic-007-filemenu.png` (File menu with the new actions),
`/tmp/sic-007-np.png` (New project prompt). Creating a note from the Ideas folder
menu wrote `Notes/Ideas/Fresh idea.md` and opened it under that folder.

## Log

- 2026-12-09: started; read the shell, tree rows, editor, tab strip, calendar and
  project surfaces, and checked the pinned `gpui-kit` 0.11.0 for a non-tree-sitter
  highlighter.
- 2026-12-09: `app-core`: one walk policy for notes and folders, `list_folders`,
  `create_folder`, `rename` and `trash` (`.trash/`, collision counter); vault suite
  grew to 18 tests.
- 2026-12-09: editor: `gpui-kit/syntect`, `EditorState` with the Markdown language and
  no gutter or folding; the save/dirty/caret contract is unchanged (132 tests still
  green after the swap).
- 2026-12-09: tree: `TreeRow`/`tree_rows` (folders first, folded set, names without
  `.md`), folder toggle persisted as `<state>/collapsed`, row menus, toolbar and empty
  state, `PaletteMode::{NewFolder,RenameNote,NewProject}` with a prompt target, rename
  re-pointing tabs and folded paths, trash closing tabs.
- 2026-12-09: view tabs: `showing_view` separates "which view is open" from "which
  surface is showing"; calendar/project stay in the tab strip, Agenda opens the
  calendar, Projects keeps its action list.
- 2026-12-09: tests: 141 in `app-ui` (tree order, create in folder, empty folder,
  rename, trash and dirty refusal, calendar tab, agenda surface, project creation).
  `check.sh` green. X11 evidence listed above.

## Result

Done. The Notes pane is a folder tree with create, rename, reveal and trash actions on
right-click (and the same commands in File for keyboard users), notes are highlighted
with syntect while the raw buffer and save contract stay as they were, and the calendar
and project surfaces live in the tab strip instead of replacing the note tabs. New
project writes `Projects/<name>.md` with `type: project` frontmatter.

## Follow-ups

- Rename does not rewrite `[[wikilinks]]` that pointed at the old name.
- Trash is a reversible move with no confirmation, undo or bin browser; add one when
  users can hit it by accident.
- The tree rebuilds and renders every visible row per frame; virtualise before a vault
  with thousands of notes.
- Folder rows are pointer-only; add keyboard fold/unfold (left/right) when the tree
  gains a folder selection.
- New project always targets a top-level `Projects/` folder; make it configurable with
  the capture note.
