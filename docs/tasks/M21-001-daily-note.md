---
id: M21-001
title: Daily note
phase: M21
status: doing
depends_on: []
branch: task/M21-001-daily-note
---

## Goal

One command (and a key) opens today's note, creating it on first use.

## Scope

In: `Open daily note` palette command and the `note::OpenDailyNote` action (default
`ctrl-shift-d`, rebindable); setting `daily_folder` (default `Daily`); the note is
`<daily_folder>/YYYY-MM-DD.md` holding `# YYYY-MM-DD`.
Out: the plan's `daily_format` setting (YAGNI: an ISO name sorts and links; add the
option when someone needs another name), templates for it (M21-002), calendar links.

## Acceptance criteria

- [ ] The command creates `Daily/<today>.md` once, then only opens it.
- [ ] `daily_folder` loads from settings; an unsafe value (absolute, `..`, dot segment,
      `calendar`) is ignored with a warning.
- [ ] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
