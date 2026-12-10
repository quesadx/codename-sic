---
id: M10-004
title: Cut task metadata, follow-ups and GitHub token
phase: M10
status: done
depends_on: [M10-002a]
branch: task/M10-004-cut-metadata
---

## Goal

The task `project:`, `repo:` and `follow-up:` metadata stops being stored, displayed or
queried; the parser still strips the tokens from titles for old lines. The forge,
follow-up refresh, `octocrab`/`tokio` and the GitHub secret path are deleted. The index
drops the unused task columns and `tasks_project` in one migration.

## Context

- M10-002a removed `project:` grouping from the UI but the fields still flowed through
  the parser, index and row details, and the follow-up refresh was still a command.
- Files are the source of truth; the index is disposable, so the migration only has to
  land on open and a rebuild must produce the same result.
- D-0029 is superseded; D-0014 and D-0032 are amended. The task model keeps due,
  scheduled, priority and status.

## Scope

In: `app-core/src/{task,index}.rs`, `app-calendar/src/todo.rs`,
`app-git/{Cargo.toml,src/lib.rs}` (deleted `src/forge.rs`), `app-sync/src/secrets.rs`,
`app-cli/src/main.rs`, `app-ui/src/shell/{mod,panes,rows,render,sidebar,vault,tests}.rs`,
`app-ui/Cargo.toml`, `docs/decisions/0037-no-task-metadata.md`, D-0014/D-0029/D-0032
status lines, this task file.

Out: the notes/tasks/projects model (M10-001/002/005), docs and release note (M10-006),
remote sync deletion (stays dormant, D-0034).

## Acceptance criteria

- [x] `TaskMetadata` has no project, repo or follow-up field; the parser still removes
      those tokens from the title and leaves malformed text in the title.
- [x] `TaskRecord`, `TaskQuery`, the task table and row details carry only scheduled,
      due and priority; a migration drops `project`, `repo`, `follow_up` and
      `tasks_project`; an old-schema database opens and a rebuild matches a fresh one.
- [x] No follow-up action, `ctrl-shift-r`, `FollowUpLoad`, `follow_ups_message`,
      `Forge` or `parse_follow_up` remains; no task row prints follow-up state.
- [x] `app-git` has no `octocrab` or `tokio`; `cargo tree -p app-git` shows neither.
- [x] `SecretKind` has no GitHub entry and `sic secret` no longer advertises `github`;
      D-0032 is amended and D-0029 is superseded by D-0037.
- [x] VTODO task fields no longer map project/repo/follow-up categories.
- [x] Tests cover the parser shim, migration and removal; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
nix develop -c cargo tree -p app-git
```

## Log

- 2026-12-10 agent: branch `task/M10-004-cut-metadata`. `TaskMetadata`, `TaskRecord`,
  `TaskQuery` and the `tasks` insert keep only scheduled/due/priority; old
  `project:`/`repo:`/`follow-up:` tokens parse into `ParsedField::Ignored` and are
  stripped from the title.
- 2026-12-10 agent: migration 4 drops `tasks_project`, `project`, `repo` and
  `follow_up`; a test builds the v3 schema, inserts an old row, migrates and checks the
  columns and index are gone. The schema constant keeps the old columns so fresh and
  existing databases take the same path.
- 2026-12-10 agent: `app-git` loses `forge.rs`, `Forge`, `octocrab` and `tokio`;
  `cargo tree -p app-git` shows neither crate. `app-sync` drops the GitHub secret and
  `app-cli` no longer offers it; D-0037 records the model change.
- 2026-12-10 agent: the follow-up action, binding, load/state types, completion path and
  row labels are gone; `app-ui` no longer depends on `app-sync`. VTODO mapping keeps
  status, dates and priority only.
- 2026-12-10 agent: `cargo test --workspace` green (app-ui 203); `./scripts/check.sh`
  green; `cargo tree -p app-git` has no octocrab/tokio.
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/sic-m10d-vault`; Tasks showed
  `[ ] ship parser · due 2026-12-01` and `[x] old task` even though the source line still
  carries `project: M3 repo: sic follow-up: …`. Screenshot:
  `/tmp/opencode/sic-m10d-tasks.png`.

## Result

Done. A task line's old project/repo/follow-up tokens are stripped from the title but
never stored, shown or queried, and the index migration removes their columns and
`tasks_project`. The forge, follow-up refresh, automatic completion, `octocrab`, `tokio`,
the `Forge` trait and the GitHub keyring secret are deleted; the VTODO mapping keeps only
summary, status, dates and priority. Verification: the workspace test suite passes (203
app-ui tests), the full check is green, and `cargo tree -p app-git` contains neither
`octocrab` nor `tokio`. The X11 screenshot above records a clean title over an old line.
