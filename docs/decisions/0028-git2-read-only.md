# D-0028: Read-only git2 boundary

- Status: accepted
- Date: 2026-11-26
- Task: M5-003

## Context

Stack §8 chooses `git2` 0.21 with `default-features = false` for local repository
operations and the system `git` CLI for anything needing network, credentials, hooks or
the user's SSH setup. Projects link repos through `repos:` frontmatter and the dashboard
needs branch, status, ahead/behind and recent commits. The dependency must not pull
OpenSSL or a second TLS provider.

## Decision

- New `app-git` crate with `git2 =0.21` and `default-features = false`. The default
  feature set is empty; `openssl-sys`, `ssh` and `https` stay off. `libgit2-sys`
  `0.18.8+1.9.7` probes for a system libgit2 and builds the bundled C library when the
  probe fails, which is what happens in the dev shell. `cargo tree -p app-git` shows
  `git2 → libgit2-sys` and no `openssl-sys` or `aws-lc-sys`.
- The public API is read-only: `snapshot(path, log_limit)` discovers the repository
  (walking up like git), reports HEAD branch or detached/unborn state, staged, unstaged,
  untracked and conflicted counts, ahead/behind against the configured upstream, and the
  newest commits. No staging, commit, checkout, fetch, pull, push, clone or credential
  handling is exposed.
- Path policy lives in `app-projects::repo_path`: absolute entries are kept, relative
  entries are joined to the vault root, empty entries are dropped. `app-ui` loads one
  snapshot per entry in the background and renders failures per repo; one broken link
  never hides another repo or the project.
- Ahead/behind is computed with `graph_ahead_behind` only when the local branch has an
  upstream; otherwise both counts are zero. A repository without commits is valid and
  shows its unborn branch with an empty log.
- Network and write operations remain a later task using the system `git` CLI, as
  required by stack §8.

## Consequences

The dashboard works offline and cannot mutate a repository. The build pays the bundled
libgit2 C compile once; git2 and libgit2-sys are exact-pinned only by the `0.21` range
until an upgrade task validates them. If a future read path is better served by `gix`,
both can coexist behind the same `app-git` API. Upstream detection depends on the user's
git config (remote/merge refs); a local branch without an upstream simply reports zero.
