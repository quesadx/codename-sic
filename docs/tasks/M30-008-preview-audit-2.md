---
id: M30-008
title: Second preview audit — calendar, tasks, projects and flow fixes
phase: M30
status: done
depends_on: []
branch: "task/M30-008-preview-audit-2"
---

## Goal

Nothing a preview user does in calendar, tasks or projects destroys data silently, writes
the wrong thing, or ends in a dead end; the same action has the same name and safety on
every surface.

## Context

Preview plan ([plans/preview.md](../archive/plans/preview.md)). A second read-only audit on
2026-12-14 (four parallel reviewers: tasks, calendar, projects, UI flow) produced ~50
findings after M30-006. This task fixes the data-loss, wrong-result and dead-end ones and
the cheap naming ones; feature-sized items go to the follow-up list in the Result.

## Scope

In: the items in the Log, each checked against the code before fixing.
Out: Obsidian Tasks fields (✅ 🛫 ➕ 🔁, `[/]` marks), Windows zone names, editing one
occurrence, nested-repo task ownership redesign — listed as known limits or follow-ups.

## Acceptance criteria

- [x] Every fixed item has a test or is a one-line guard/label named in the Log.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created. Four read-only reviewers (tasks,
  calendar, projects, UI flow) reported ~50 findings; each fixed one below was read in the
  code first.
- 2026-12-14 calendar: (1) a moved occurrence (`RECURRENCE-ID`) deleted the whole series
  with no prompt; rows now carry `moved` and ask "Delete series…"
  (`a_moved_occurrence_is_marked_so_deleting_it_asks_for_the_series`). (2) the form's
  Delete on a series trashed it at once; it now says "Delete series…" and opens the same
  dialog, and the form closes on confirm (`the_form_deletes_a_series_only_after_asking`).
  (3) an untouched End keeps the event's length: zero-length and 24-hour events save,
  and moving the start past the end no longer makes a 23-hour event
  (`an_untouched_end_keeps_the_event_length`). (4) moving a `BYDAY`-style series kept
  shifting skipped days off the pattern; they now follow only the time
  (`a_weekday_series_keeps_its_skipped_days_on_their_weekday`). (5) the occurrence limit
  was shared per file, so an endless series hid the others; each series expands alone
  (`an_endless_series_does_not_starve_another_in_the_same_file`). (6) the reminder's
  "Starts at" used the file's zone; it uses the viewer's clock
  (`the_start_in_a_reminder_is_on_the_viewers_clock`). (7) the project hub and note
  panel showed a series occurrence that started earlier today as "next"
  (`next_skips_a_series_occurrence_that_started_earlier_today`).
- 2026-12-14 File menu: Save, Rename note and Move note to trash acted on the hidden
  last note while a view tab was in front; they follow the palette's rule now (guard).
- 2026-12-14 tasks: (1) the row menu and the selection kept list indices, so a reload
  could make Toggle, Set/Clear due date or Space act on another task; the menu keeps the
  task and the selection follows it (`the_selection_follows_its_task_when_a_reload_re_sorts`,
  existing `a_toggled_task_leaves_its_filter_and_the_selection_stays_listed`). (2) a
  fence in frontmatter made a task untogglable; toggle and dates parse the body like
  the index (`task::parse_note`, `a_fence_in_frontmatter_does_not_hide_the_body_tasks`).
  (3) `project:`/`repo:`/`follow-up:` mid-title ate words; they go only from the
  trailing run, as D-0037 says (`old_project_fields_mid_title_are_words`). (4) Open note
  put the caret on a heading with the same words, and did nothing when the note was
  already open (`opening_a_task_skips_a_heading_with_the_same_words`). (5) a new due date
  goes before an Obsidian block ID (`a_new_due_date_goes_before_a_block_id`). (6)
  capture drops a dangling `until` (audit cases test). (7) a due-date write or capture
  while a toggle writes in the background is refused with a message (guard). (8)
  `shift-d` on a scheduled-only task says why nothing changed (guard).
- 2026-12-14 projects: (1) Use folder as project from the tree menu failed silently and
  refused `C# Basics`-style names; errors outside the palette are toasts and any
  existing folder without hidden segments is accepted. (2) a linked in-vault repository
  follows a folder rename (`retarget_follows_a_linked_repository_inside_the_vault`).
  (3) with a repositories folder set, the Repos palette ends in "Choose another folder…"
  for the native picker (updated `link_repository_lists_…`). (4) New project on a
  missing project's name brings it back instead of erroring
  (`new_project_brings_a_missing_one_back`). (5) a plain project inside a repository
  says "is inside a repository" when New task routes to the inbox. (6) progress reads
  "n of m tasks closed", the status bar's word, since cancelled tasks count.
- 2026-12-14 flow: Escape closes the Projects list like the other view tabs (test
  asserts it now); "New event in project" joins the palette; the "changed on disk" bar's
  Reload and Overwrite are palette commands and `ctrl-s` on a conflict says what to do
  (conflict test); "Move note to folder" is a note command; Group/Ungroup show `ctrl-g`;
  Home's button says "Set due date".
- 2026-12-14 README Known limits: Obsidian Tasks fields and marks, series with moved
  occurrences, the two-year repeat window, Windows zone names.
- 2026-12-14 not fixed here, filed as [M30-009](M30-009-audit-follow-ups.md): 17
  smaller items (alarm DESCRIPTION, event list order, `next fri`, two `📅`, CRLF
  capture, due keys on the Day list and Home, nested repo tasks, ignored/case/symlink/
  bare repositories, Delete vs Move to trash wording, palette/menu parity, view toggle
  rule, Home keys).

## Result

Done. Deleting from a series always asks, from a row, a moved occurrence or the form;
editing an event keeps its length unless End is changed; series keep their skipped days
and their own occurrence budget; reminders show local time. Task rows, menus and keys act
on the task they show after any reload; toggles and dates work with any frontmatter;
titles keep their words. Project errors from the tree are visible, repository links
follow renames and are never locked to one folder. Conflicts and Move note need no
pointer. Follow-ups: [M30-009](M30-009-audit-follow-ups.md).
