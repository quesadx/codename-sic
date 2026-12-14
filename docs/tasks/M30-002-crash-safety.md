---
id: M30-002
title: Crash and data-safety pass
phase: M30
status: done
depends_on: [M30-006]
branch: "task/M30-002-crash-safety"
---

## Goal

A crash or kill never truncates a file or drops a dirty buffer without a prompt, and a panic leaves a log.

## Context

Preview plan ([plans/preview.md](../archive/plans/preview.md)), Step 2.

## Scope

In: kill mid-save and mid-rename (atomic writes), dirty buffers on quit, a panic hook that writes to the logging dir. Out: crash reporting to any service.

## Acceptance criteria

- [x] An interrupted save leaves the old or the new file, never a truncated one.
- [x] A panic leaves a readable log line in the log directory.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: writes reviewed: notes (`app-core::vault::atomic_write`/`atomic_create`),
  calendar resources (`app-calendar::store`), settings, workspace and the registry
  (`app-runtime::config::write_atomic`) all write a same-directory temp file, sync and
  rename (or hard-link for create), so a kill leaves the old or the new file. A kill
  can leave a `.name.PID.N.tmp` beside the note: dot-prefixed and not `.md`, so the
  vault walk and the index skip it. Quit and window close already route dirty tabs and
  event drafts through the Save / Discard / Cancel dialog (`editor.rs`,
  `on_window_should_close`); a kill has no prompt by nature and loses only the unsaved
  buffer, never the file.
- 2026-12-14: no panic hook existed, so a desktop launch that panicked left nothing.
  `logging::install_panic_hook` logs the panic and appends it with a backtrace to
  `<log dir>/panic.log` synchronously (the file logger is non-blocking and can lose
  the line on abort), then runs the default hook. Test: the panic assertion added to
  `logging_writes_a_startup_line_and_messages_to_a_file`.
- 2026-12-14: not exercised by killing a live GUI save (timing it is not repeatable);
  atomicity rests on the rename design and the existing write tests.

## Result

Done. Every user-file write is temp-sync-rename; leftovers from a kill are hidden temp
files; a panic leaves `panic.log` in the log directory. Follow-up: none.
