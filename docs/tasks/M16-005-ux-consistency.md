---
id: M16-005
title: UX consistency pass over labels and rows
phase: M16
status: done
depends_on: [M16-004]
branch: task/M16-005-ux-consistency
---

## Goal

Names and row text mean the same thing wherever they appear, found by running each view
in Xephyr with a seeded vault.

## Scope

In: label and copy mismatches against DESIGN.md. Out: new features, behaviour changes to
filters, file watching, stack changes.

## Acceptance criteria

- [x] The quick switcher and search hits hide the Markdown suffix.
- [x] The palette names the capture prompt for what it takes (task or event).
- [x] A Projects row labels its last-edit date.
- [x] The event form's Date button aligns like its neighbours.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Log

- 2026-12-13 agent: started in worktree `ksic-m16-005`; Xephyr :197 with a seeded vault.
- 2026-12-13 agent: Xephyr :197 (1440x900, isolated XDG dirs, seeded vault) tour of Home,
  Tasks, Calendar, Projects, hub, a note, menus, palette, capture and the event form.
  Fixed: the quick switcher and search hits showed `.md`; the palette said `Capture task`
  for the prompt that also takes events (now `Capture task or event`); a Projects row read
  `next 12 Dec - 13 Dec` like a range (now `edited 13 Dec`); the event form's Date button
  was centred while Time, Categories and Link are left-aligned. After-fix screenshots
  checked in Xephyr. `cargo test -p app-ui` 357 passed.

## Result

Done: the four fixes above, DESIGN.md updated. Found but not changed (behaviour or larger
than polish), for a follow-up:

- Home's Today section lists overdue tasks, but its `+n` link and the Tasks `Today`
  filter show only tasks due today, so counts disagree. Pick one meaning for Today.
- Right-clicking a tree row does not mark the row the menu acts on; the selected note
  stays highlighted, which misleads.
- The top-bar menu strip stays open after its dropdown is dismissed elsewhere.
- Palette prompts (new note, capture) keep the search magnifier.
- Calendar pills spend four characters on `[ ]`, leaving titles truncated.
