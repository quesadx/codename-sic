# D-0037: No task metadata, forge follow-ups or GitHub token

- Status: accepted
- Date: 2026-12-10
- Task: M10-004
- Supersedes: D-0029
- Amends: D-0014, D-0032

## Context

The project model is now a vault folder (D-0036). Task `project:`, `repo:` and
`follow-up:` tokens were the only link from a task to a project, but the app never wrote
them, they broke on rename, and they duplicated what folder membership already says. The
follow-up refresh added a second product: a syntax, a network path, `octocrab`/`tokio`
in `app-git` and a GitHub secret. None of it can create or edit work.

## Decision

- `TaskMetadata` keeps scheduled, due and priority only. The parser still recognizes and
  strips `project:`, `repo:` and `follow-up:` tokens at the end of a line so old tasks
  display a clean title; the values are discarded. That shim is removed once no old
  lines remain.
- `TaskRecord`, `TaskQuery` and the SQLite `tasks` table carry no project, repo or
  follow-up columns. Migration 4 drops the columns and `tasks_project`; the task query
  filters by status and `due <= date` only. The index stays disposable: a rebuild from
  files produces the same rows.
- `app-git` loses `forge.rs`, the `Forge` trait, GitHub resolution and the `octocrab` and
  `tokio` dependencies. It keeps only read-only `git2` snapshots (D-0028).
- The `followups::RefreshFollowUps` action, `ctrl-shift-r`, `FollowUpLoad`,
  `follow_ups_message`, automatic completion and follow-up row states are deleted.
- `SecretKind` loses `GitHub`; `sic secret` no longer offers `github` and the app never
  reads `SIC_GITHUB_TOKEN`. The keyring stays for dormant CalDAV, WebDAV and Google
  Drive secrets (D-0034).
- VTODO mapping keeps summary, status, dates and priority; the project/repo/follow-up
  categories are no longer written or read.

## Consequences

A task belongs to a project because its note lives in the project folder (M10-001/005),
not because of a tag. Old files keep their tokens and show clean titles, but the tags no
longer group or resolve; the release note calls this out. The dependency tree loses the
GitHub client and its runtime, and the app has one fewer secret to enroll. Restoring
forge integration would be a new, explicit feature rather than dormant code.
