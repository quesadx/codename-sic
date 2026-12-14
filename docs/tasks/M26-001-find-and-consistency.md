---
id: M26-001
title: Find in note, [[ completion and a UI consistency pass
phase: M26
status: done
depends_on: []
branch: "task/M26-001-find-in-note"
---

## Goal

A whole-app UI/UX walk under Xephyr closes the gaps a daily user hits: the editor
gains find-in-note and `[[` link completion, every keyboard entry point gains a
pointer path, and the surfaces that disagreed (Home vs Tasks Today, a menu strip that
never folds, palette naming, unreadable light-mode code) agree.

## Context

DESIGN.md (Structure, Rules), PRODUCT.md (Surfaces), D-0045 (tabs), M15-004 (Tasks
filters), M9-003 (zorite editor). The vendored zorite 0.11.13 already ships host-driven
find highlights (`find_in_source`, `set_search`) and `bounds_for_offset`; ksic used
neither.

## Scope

In:

- `ctrl-f` find bar over the active note (`note::FindInNote`, File menu, palette).
- `[[` completion in the editor from the vault's notes.
- File menu: New note from template, Open daily note, Capture task or event, Find in
  note and Command palette.
- Palette: the View toggles, Change vault folder, and note commands while a note is
  in front; `Go to garden` and `Go to note` naming; View `Reading view` label.
- The menu strip folds after a row runs or a click outside the top bar.
- Tasks Today lists due today or late, as Home does.
- Inline code uses the text colour (light-mode contrast, one accent).

Out:

- Callout rendering, rounded code-block corners and code-block width: zorite paints
  them; a vendor patch is its own task.
- Dialog titles are the kit's 16px semibold; overriding them drops the accessible
  name (`Dialog::title` only names plain text). Left as the kit draws them.
- Find in the reading view (find leaves it instead) and select-on-match (zorite has no
  selection setter; the caret moves to the match start).

## Acceptance criteria

- [x] `ctrl-f` opens the bar, highlights matches live, Enter/shift-Enter step and wrap,
      Escape closes and returns focus to the note at the match.
- [x] `[[` lists matching notes; Enter/Tab writes the link, Escape keeps the text and
      keeps the list shut for that `[[`.
- [x] Every File/View action has a palette entry and every palette navigation entry
      has a menu path.
- [x] The menu strip folds after use; Home Today and Tasks Today list the same tasks.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-ui
nix develop -c ./scripts/check.sh
```

UI: Xephyr `:177` with `KSIC_WGPU_GL=1`, app run inside `nix develop` (the binary
needs the shell's Vulkan/EGL libraries), on a scratch vault with two course
projects, a recurring lecture and dated tasks.

## Log

- 2026-12-14 agent: walked Home, Tasks, Calendar, Projects, a hub, a note, the
  palette, capture, the event form, the three menus, the right panel, light theme and
  Garden under Xephyr. Findings: no find in note; no `[[` completion; no pointer path
  to the command palette, daily note, templates or capture; View toggles missing from
  the palette; `Open garden` vs `Go to <view>`; `Toggle preview` vs Live/Source/
  Reading; `Go to a note` vs `Go to note`; menu strip stayed out after use; Tasks Today
  said "Nothing due today" while Home Today listed an overdue task and its `+n` link
  opened that empty filter; yellow inline code unreadable in light mode.
- 2026-12-14 agent: find bar (`shell/find.rs`) on zorite's `set_search`; screenshot
  showed `al` highlighted in three places, Enter stepping 2 of 3 → 3 of 3, Escape
  returning the caret to the match.
- 2026-12-14 agent: `[[` completion (`shell/link_complete.rs`) through a keystroke
  interceptor, because key bindings dispatch before element key listeners; screenshot
  showed `[[sq` listing SQL basics under the brackets, Enter writing `[[SQL basics]]`.
- 2026-12-14 agent: palette/menu coverage, strip folding, Today filter, code colour;
  updated the tests that assumed the old strip and filter. 397 app-ui tests pass;
  `./scripts/check.sh` "all checks passed".

## Result

Shipped find in note (`ctrl-f`), `[[` completion, full menu/palette coverage, a
transient menu strip, one Today set across Home and Tasks, and readable inline code.
New tests: `find_in_note_steps_through_matches_and_closes`,
`typing_a_wikilink_offers_notes_and_enter_writes_the_link`,
`a_click_outside_the_top_bar_folds_the_menu_strip`,
`a_link_names_the_file_unless_another_note_shares_it`. DESIGN, PRODUCT and the README
keymap describe the changes. Follow-ups (not filed): zorite callouts and square code
blocks need a vendor patch task; select-on-match needs a zorite selection setter.
