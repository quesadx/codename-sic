---
id: M10-004
title: Cut task metadata, follow-ups and GitHub token
phase: M10
status: doing
depends_on: [M10-002a]
branch: task/M10-004-cut-metadata
---

## Goal

The task `project:`, `repo:` and `follow-up:` metadata stops being stored, displayed or
queried; the parser still strips the tokens from titles for old lines. The forge,
follow-up refresh, `octocrab`/`tokio` and the GitHub secret path are deleted. The index
drops the unused task columns and `tasks_project` in one migration.

## Context

- M10-002a removed `project:` grouping from the UI but the fields still flow through
  the parser, index and row details, and the follow-up refresh is still a command.
- Files are the source of truth; the index is disposable, so the migration only has to
  land on open and a rebuild must produce the same result.
- D-0029 is superseded; D-0014 and D-0032 are amended. The task model keeps due,
  scheduled, priority and status.

## Scope

In: `app-core/src/{task,index}.rs`, `app-calendar/src/todo.rs`,
`app-git/{Cargo.toml,src/lib.rs}` (delete `src/forge.rs`), `app-sync/src/secrets.rs`,
`app-cli/src/main.rs`, `app-ui/src/shell/{mod,panes,rows,render,sidebar,status_bar,vault,tests}.rs`,
`docs/decisions/0037-no-task-metadata.md`, D-0014/D-0029/D-0032 status lines, this task
file.

Out: the notes/tasks/projects model (M10-001/002/005), docs and release note (M10-006),
remote sync deletion (stays dormant, D-0034).

## Acceptance criteria

- [ ] `TaskMetadata` has no project, repo or follow-up field; the parser still removes
      those tokens from the title and leaves malformed text in the title.
- [ ] `TaskRecord`, `TaskQuery`, the task table and row details carry only scheduled,
      due and priority; a migration drops `project`, `repo`, `follow_up` and
      `tasks_project`; an old-schema database opens and a rebuild matches a fresh one.
- [ ] No follow-up action, `ctrl-shift-r`, `FollowUpLoad`, `follow_ups_message`,
      `Forge` or `parse_follow_up` remains; no task row prints follow-up state.
- [ ] `app-git` has no `octocrab` or `tokio`; `cargo tree -p app-git` shows neither.
- [ ] `SecretKind` has no GitHub entry and `sic secret` no longer advertises `github`;
      D-0032 is amended and D-0029 is superseded by D-0037.
- [ ] VTODO task fields no longer map project/repo/follow-up categories.
- [ ] Tests cover the parser shim, migration and removal; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
nix develop -c cargo tree -p app-git
```

## Log

- 2026-12-10 agent: cut from the tasks/projects plan; branch pending.

## Result
