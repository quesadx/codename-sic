# D-0029: GitHub follow-ups and automatic completion

- Status: superseded by D-0037
- Date: 2026-11-26
- Task: M5-005

## Context

Stack §7 defines a follow-up as a task with a link target that resolves when the linked
issue or pull request closes; §8 chooses `octocrab` for GitHub behind a `Forge` trait and
the system `git` CLI for network git. M5 needs the smallest read-only forge path that
works anonymously on public repositories, distinguishes merged pull requests, and never
loses a task edit. Keyring storage belongs to M6.

## Decision

- `app-git` parses only `https://github.com/{owner}/{repo}/issues/{n}` and
  `/pull/{n}` URLs (`http` and `www` accepted, fragment/query/trailing slash ignored).
  Notes, commits, branches, other hosts and malformed values are reported as unsupported
  links and skipped; they never fail the refresh.
- `Forge` is a `Send + Sync` trait with a synchronous `resolve` returning
  `FollowUpState { title, state, updated }`, where state is `open`, `closed` or `merged`.
  `GitHubForge` is the only implementation. It owns a current-thread Tokio runtime,
  builds the octocrab client inside that runtime, and runs one blocking request per
  unique link.
- `octocrab = 0.54.9` (the latest 0.54 patch; the stack named 0.54.7) is used with
  `default-features = false` and only `default-client`, `follow-redirect`, `rustls`,
  `rustls-ring` and `timeout`. This deliberately drops the default
  `jwt-aws-lc-rs` feature, so `aws-lc-sys` stays out of the tree. `chrono` comes with
  octocrab and is covered by the existing unmaintained-crate warning policy (D-0002).
- The token comes from `SIC_GITHUB_TOKEN` when set and is never written to settings.
  Without it, public repositories use GitHub's anonymous rate limit. M6 replaces the
  environment variable with the OS keyring.
- `followups::RefreshFollowUps` (`ctrl-shift-r`; `ctrl-shift-f` moved to full-text
  search in M7-002) runs from any pane. It builds a
  throwaway index, resolves every unique link in the background, records per-link state
  or error keyed by the original URL, shows `follow-up open/closed/merged` on task rows,
  and prints a summary in the sidebar.
- Automatic completion is conservative: only `todo` tasks whose link is closed or merged
  are completed. Each note is re-read from disk, tasks are matched by source start offset
  plus title plus current todo state, only the checkbox byte changes, and the note is
  written at most once through the atomic vault write. A dirty open note is skipped; a
  stale or missing line is skipped; API errors write nothing.
- No periodic refresh, webhooks, notifications, comment/CI status, forge writes,
  GitLab/Gitea/Forgejo or enterprise hosts in this task.

## Consequences

Follow-ups resolve end to end for public GitHub issues and pull requests without an
account, and with a token for higher limits and private repositories. The app remains
read-only toward GitHub and cannot change a repository. An anonymous refresh costs one
request per unique link; large follow-up lists can hit the 60-request hourly limit, which
is surfaced as an error without touching files. GitLab and Gitea stay additive behind
`Forge` when they are needed.
