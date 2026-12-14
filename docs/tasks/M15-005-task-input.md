---
id: M15-005
title: Task input, date picker and capture routing
phase: M15
status: done
depends_on: [M15-002, M15-004]
branch: task/M15-005-task-input
---

## Goal

Hand-typed and captured dates work, capture previews what it parsed, the date picker is
one reusable component, and capture routes to the active note, then the inbox. D-0047 and
D-0048 must be accepted before this starts.

## Context

- Read `due:YYYY-MM-DD` and `[due:: YYYY-MM-DD]`; the app never writes them and
  normalises to 📅 on edit.
- Natural date grammar, `!high`/`!med`/`!low`, the trailing-token rule and the `\` escape
  are D-0047's. Times and ranges are parsed here but only M15-010 uses them to make
  events; in this task a time token is left in the title.
- Routing (D-0048): the active note tab; else the inbox from M15-002. The hub's
  `Tasks.md` joins in M15-007. A note inside a repo routes to the inbox and the prompt
  says so.
- The picker is the shared date input, also used by M15-006 and M15-010.

## Scope

In: `due:` read support, the capture parser and live preview, the date picker component,
the priority mark, capture routing, stopping per-folder `Inbox.md` creation, proptests.

Out: events from the prompt (M15-010), hub `Tasks.md`, recurrence, `@note` targets,
"Move to…".

## Acceptance criteria

- [x] `due:2026-12-14` and `[due:: 2026-12-14]` show as due dates; saving never rewrites
      them except to normalise to 📅 on a date edit.
- [x] `Call mom fri !high` writes `- [ ] Call mom ⏫ 📅 <date>` (the parser reads
      either order); `Fri night party` and `Read ch.4` stay titles; `\` escapes the parse.
- [x] The prompt shows the parsed date and priority before Enter and the target as
      `Add to <note>`.
- [x] The picker offers Today / Tomorrow / Next week / pick and clear, and replaces the
      typed-text `d` flow (key kept).
- [x] Capture in a note appends to that note, saving a dirty buffer first and refusing
      with the error shown if that fails; on a view tab it appends to the inbox; inside a
      repo it appends to the inbox and says so.
- [x] No new per-folder `Inbox.md` is created; existing ones stay ordinary notes and their
      tasks still count.
- [x] Proptests for the date/priority parser; test: capture in a note appends to that note.
- [x] X11 screenshots of the prompt preview and the picker recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: started on the user's instruction. D-0047 and D-0048 are still `proposed`;
  nothing here contradicts them.
- 2026-12-12 agent: **reading `due:`.** `app-core::task` reads `due:YYYY-MM-DD`,
  `[due:: YYYY-MM-DD]` and `(due:: YYYY-MM-DD)` as a due date (the `(…)` form is the other
  Dataview inline-field spelling). A malformed one stays in the title. They are never written:
  `set_due` already replaced the whole token, so a date edit normalises it to `📅` and saving
  or toggling leaves the bytes alone. Existing indexes hold these tasks without the date, and a
  rescan skips unchanged notes, so schema migration 5 blanks every note's hash and stat and the
  next scan re-reads each note once (test: a migration test that opens a pre-migration index).
- 2026-12-12 agent: **the parser** is `app-core::capture::parse(input, today)` (domain crate, no
  GPUI; `jiff` only). It implements D-0047's grammar and trailing-token rule exactly: dates
  (`today`, `tomorrow`, weekday names strictly after today, `in Nd`/`in Nw`, zero-padded `MM-DD`
  next occurrence, `YYYY-MM-DD`), `!high`/`!med`/`!low`, times and ranges (`14:00`, `2pm`,
  `2:30pm`, `14:00-16:00`, `2-4pm`, `11-1pm` read as 11am-1pm), one date/time/priority at most,
  stop at the first non-token, a leading `\` turns it off. Choices where the ADR was silent:
  a token is only taken while a title word remains, so a lone `fri` or `fri !high`'s `fri` stays
  the title; a finished line (`… ⏫ 📅 2026-12-18`) reads back, so `captured task 📅 2026-12-02`
  keeps its date (the old behaviour, and a pasted line must not gain a `📅` title word);
  `⏳ date` is a scheduled date and is left in the title. Times are parsed but a task keeps the
  time text in its title, as the task says; a time with no date sets the date to today (D-0047),
  so `Call mom 14:00` is a task due today with `14:00` in the title until M15-010 makes it an
  event. A proptest found a real bug (`in 📅` sliced inside a multi-byte character in the
  relative-date reader); fixed, the regression seed is committed.
- 2026-12-12 agent: **writing.** `Capture::task_text()` gives `Call mom ⏫ 📅 2026-12-18`
  (priority mark, then due); `Priority::symbol` is new. The prompt writes through the unchanged
  `append_capture`, so line endings, atomic create/write and the refuse-on-concurrent-change
  check (re-read, compare, then write; a vanished-then-appeared target wins) are as before.
- 2026-12-12 agent: **routing** (`Shell::capture_route`): the selected note tab; else the
  `inbox` setting. A view tab (Tasks, Calendar, project page, Garden) is the inbox even with a
  note open behind it, per D-0048. A note under a folder holding `.git` routes to the inbox and
  the prompt's line says so (`design is in a repository, adding to Inbox instead`). The vault
  root is not a repo candidate: a vault kept in git would otherwise have nowhere to capture.
  `PROJECT_INBOX`, `project_capture_path` and `note_capture_target` are gone, so no per-folder
  `Inbox.md` is created; existing ones are ordinary notes and their tasks still list (test). The
  project page's **New task** goes through the same route, so until M15-007 gives the hub a
  `Tasks.md` it adds to the inbox and says `Add to Inbox`.
- 2026-12-12 agent: a dirty target note is saved first through `try_save_tab` (the normal save
  path, which re-reads and refuses on a conflict). If it fails the prompt stays open with the
  reason (`changed on disk: reload or save it before capturing`, or the write error). This
  replaces the old refusal for an unsaved buffer; the test was rewritten as two (saves first;
  refuses on conflict, disk untouched). `STALE_CAPTURE` no longer says "Inbox".
- 2026-12-12 agent: **prompt.** The placeholder and the row read `Add to <note>`; the footer
  line follows every keystroke (`on_query` notifies): `Task - Fri 18 Dec - high`, and the repo
  hint after it. The separator is ` - `, as M15-004 settled (DESIGN fixes it), not the ADR's `·`;
  a date in another year carries its year. The kind is always `Task` until M15-010.
- 2026-12-12 agent: **date picker** (`shell/date_picker.rs`). The model (`DatePicker`: choices,
  keys, month cursor) is plain data with unit tests; `DateTarget` says what a choice writes
  (`TaskDue` now; M15-006 and M15-010 add event and capture targets) and the overlay renders
  from the shell like the palette. Today / Tomorrow / Next week / Pick a date / No date (only
  for a dated task); each row shows the date it will write. "Next week" is the coming Monday,
  the same day the row names. Pick opens a Monday-first month grid on the current date (or
  today): arrows move a day or a week, PageUp/PageDown a month, Enter applies, Escape steps back
  to the list and then closes; the scrim closes it. `d` and shift-d keep their keys, and the
  palette's Set/Clear due date and the row menu open the picker too. The typed prompt
  (`PaletteMode::DueDate`, `due_prompt`, `due_message`, `DUE_FORMAT`) is deleted. A refused write
  (unsaved note, stale task) stays in the picker as `date-message`. The picker is the one place
  a date is chosen; the calendar's event form still uses its own inputs until M15-006.
- 2026-12-12 agent: tests. New `tests/capture.rs` (capture in a note appends to that note, in
  order with the priority mark and date; no per-folder inbox is created; an existing one is
  untouched and still counted; a view tab captures to the inbox; the project page's New task;
  the repo route with its footer and a clean repo folder; `repo_folder` rules; the live
  preview; `\`; typed `due:` forms listed and not rewritten by a toggle) and four picker tests
  in `tasks_view.rs` (set Tomorrow by keys, pick a day from the grid, clear, Escape and scrim
  write nothing, unsaved note refuses in place). The old per-folder routing tests were
  rewritten; the three tests that read `capture_target()` as "the inbox" now read the setting.
  Proptests: `capture` (7 properties incl. word-prefix, escape, written-date round trip, weekday
  in 1..=7 days, month-day never in the past, clock times) and `task` (`due:` forms, set/clear).
  346 `app-ui` tests and 93 `app-core` unit tests pass.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passed. `graphify update .` refreshed the
  code graph; the semantic doc pass of `/graphify . --update` was not run (as in M15-003/004).
- 2026-12-12 agent: X11 evidence under Xephyr `:181` on a seeded vault (`Compilers/` is a repo
  with a `.git` folder, `Databases/Week 3.md` holds `due:2026-12-20`), screenshots in
  `/tmp/claude-1000/-home-quesadx-github-codename-sic/a601445f-0c74-4713-baa7-27af61963291/scratchpad/shots/`:
  - `01-capture-preview.png`: `Call mom fri !high` typed with `design.md` (in the repo) open:
    `Add to Inbox`, and under it `Task - Fri 18 Dec - high - design is in a repository, adding to
    Inbox instead`.
  - `02-capture-in-repo.png`: the same prompt empty; the hint alone.
  - `11-picker.png`: `d` on the `due:2026-12-20` task: the five rows with their dates and `now Sun
    20 Dec` on No date.
  - `13-month-moved.png`: Pick a date, then right-right-down: the grid on 29 Dec.
  - Enter wrote `- [ ] Existing task 📅 2026-12-29` into `Week 3.md`: the `due:` token became `📅`.
  - `21-month-today.png`: the rebuilt app after the fix for today's cell, which first drew in a
    colour that vanished on the popover; today is now the accent, as in the calendar.

## Result

Hand-typed `due:` and `[due:: …]` dates count, the capture prompt parses `Call mom fri !high`
into `- [ ] Call mom ⏫ 📅 <date>` with a live `Task - date - priority` line and the `\` escape,
and capture goes to the note you are in, else the inbox (a note in a repo, a view tab or the
project page go to the inbox, and the prompt says why). A dirty target is saved first and a
failed save keeps the prompt open. Per-folder `Inbox.md` files are no longer created. The due
date is chosen in one reusable picker (Today / Tomorrow / Next week / Pick / No date) behind the
unchanged `d` key. Parser and `due:` reading have proptests; the full check passes.

Follow-ups, already planned: M15-007 gives the hub a `Tasks.md` target (until then the project
page's New task adds to the inbox); M15-006 and M15-010 reuse the picker and the parser's time
and range output. Not done here, by scope: events from the prompt, `@note` targets, "Move to…".
D-0047 and D-0048 are still `proposed`; they need the user's acceptance.
