---
id: M21-001
title: Daily note
phase: M21
status: done
depends_on: []
branch: task/M21-001-daily-note
---

## Goal

One command (and a key) opens today's note, creating it on first use.

## Scope

In: `Open daily note` palette command and the `note::OpenDailyNote` action (default
`ctrl-alt-d`, rebindable; `ctrl-shift-d` is the editor's duplicate line); setting `daily_folder` (default `Daily`); the note is
`<daily_folder>/YYYY-MM-DD.md` holding `# YYYY-MM-DD`.
Out: the plan's `daily_format` setting (YAGNI: an ISO name sorts and links; add the
option when someone needs another name), templates for it (M21-002), calendar links.

## Acceptance criteria

- [x] The command creates `Daily/<today>.md` once, then only opens it.
- [x] `daily_folder` loads from settings; an unsafe value (absolute, `..`, dot segment,
      `calendar`) is ignored with a warning.
- [x] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: `open_daily_note` creates the folder levels (`create_note` needs its
  parent) and the note, then opens it; `open_inbox` shares `open_or_create_note`. The first
  key choice, `ctrl-shift-d`, is the editor's duplicate-lines binding; the key test caught
  it, so the default is `ctrl-alt-d`. README documents `daily_folder` and `repos_root`.
  Tests: config `daily_folder_defaults_and_refuses_unsafe_paths`,
  `the_daily_note_is_created_once_and_opened_by_its_key`. `./scripts/check.sh` green.

## Result

`ctrl-alt-d` or `Open daily note` opens `Daily/<today>.md`, creating it once.
