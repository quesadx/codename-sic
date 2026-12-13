---
id: M16-003
title: Backend hardening
phase: M16
status: done
depends_on: [M15-011]
branch: task/M16-003-backend-hardening
---

## Goal

Close audited backend defects: data-loss races, whole-operation aborts caused by one bad
file, panics on stale offsets, and silent drops of user data.

## Scope

In: `app-core` (vault, index, task), `app-projects`, `app-git`, `app-runtime` config
writes. One regression test per fix.

Out: `app-ui`, `app-sync`, the `write_note` change-check API, calendar import dedupe,
calendar delete-to-trash.

## Acceptance criteria

- [x] Trash name exhaustion errors instead of overwriting.
- [x] `rename` of a file never clobbers a file created in between.
- [x] One unreadable note does not abort rebuild/rescan/sync_paths.
- [x] One unreadable folder does not abort `list_entries`.
- [x] A corrupt index file is moved aside to `.corrupt` and recreated.
- [x] `projects.json` keeps unknown keys; bad paths are dropped; no `expect`.
- [x] `app-git` only reports a folder that is itself a repo.
- [x] `Task::set_due` cannot panic on stale offsets.
- [x] Notes over 64 MiB are rejected with a typed error and skipped by indexing.
- [x] Trailing task metadata scan is not quadratic.
- [x] Frontmatter YAML errors are logged.
- [x] Config `write_atomic` uses create_new, unique names and parent fsync.
- [ ] `nix develop -c ./scripts/check.sh` green. (Blocked by three `app-ui` tests; see Result.)

## Log

- 2026-12-12: Read every audited claim in the code; all twelve held. Added `tracing` to
  `app-core` and `app-projects` (already in the lockfile via `app-runtime`).
- 2026-12-12: Vault: `free_name` returns `Option` and `trash` errors with `TrashFull`;
  file `rename` hard-links then removes the source; `list_entries` skips unreadable
  entries below the root; reads are capped at `MAX_NOTE_BYTES` (64 MiB, `TooLarge`).
- 2026-12-12: Index: unreadable notes are logged and skipped by `rebuild`, `rescan` and
  `sync_paths`; `Index::open` moves a not-a-database/corrupt/too-new file (and its WAL
  side files) aside to `*.corrupt[.N]`; frontmatter YAML errors are logged.
- 2026-12-12: Tasks: `set_due` checks the due range still holds a due token; trailing
  metadata scan walks whitespace lazily and reads at most 8 tokens.
- 2026-12-12: `app-projects` keeps unknown keys and drops entries with empty, absolute or
  `..` paths on load; the `expect` is gone. `app-git` opens only the folder itself.
  `write_atomic` uses `create_new` with a retry loop and syncs the parent directory.
- 2026-12-13: fmt, clippy, doctests, machete, deny and the task board pass. Nextest:
  673 of 676 pass. See Result for the three failures.

## Result

Fixed: all twelve items, each with a regression test next to the code.

Notes on the tests: the `rename` change (2) is a race fix, so its test checks behaviour
(file moved, existing target refused, no leftover) and does not fail before. The
unreadable-folder test (4) is skipped when the process can read a `chmod 000` folder
(for example as root). The busy-database case (5) is covered by a classification test, not
a real lock, to avoid the 5 s busy timeout.

Behaviour changes to know about:

- `Registry::load` now drops invalid entries, and the next save removes them from the file.
- A task line with more than 8 trailing metadata tokens keeps the older ones in its title.
- `rebuild` returns the number of notes indexed, not listed.

`./scripts/check.sh` stops at three `app-ui` tests; everything else in it passes:

- `tasks_view::task_index_error_is_shown_and_notes_stay_usable` and
  `calendar_tab::calendar_events_render_when_tasks_fail` use an invalid-UTF-8 note to force
  an index error. Item 3 makes that note skipped, so these tests now assert the old
  behaviour. They need a new way to force an error; `app-ui` was out of scope here.
- `calendar_tab::a_multi_day_event_renders_on_every_covered_day` fails the same way on the
  unmodified branch, so it is not caused by this task.

Follow-ups (not attempted): a `write_note` change-check API; calendar import dedupe;
calendar delete-to-trash; an `app-ui` task to update the two tests above and decide
whether a skipped unreadable note should surface a warning in the UI.
