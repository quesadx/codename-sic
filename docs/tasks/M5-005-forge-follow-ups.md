---
id: M5-005
title: Forge follow-up resolution
phase: M5
status: done
depends_on: [M5-001, M5-003]
branch: task/M5-005-forge-follow-ups
---

> Superseded by M10-004 and D-0037: forge follow-ups, the `Forge` trait, `octocrab` and
> the GitHub secret are removed; old `follow-up:` tokens are stripped from titles.

## Goal

Resolve developer follow-ups through a forge: a task whose `follow-up:` metadata links a
GitHub issue or pull request shows whether it is open, closed or merged, and a resolved
follow-up completes the task in its note. This closes the M5 gate together with a real
linked repo.

## Context

- Stack §7: follow-up = task with a link target and a due date, "resolved automatically
  when the linked PR/issue closes (via forge API)"; §8: `Forge` trait, GitHub via
  `octocrab 0.54.7` (rustls + ring), GitLab/Gitea later.
- Stack §9: tokens belong in the OS keychain; the keyring crate arrives in M6, so M5
  reads an optional token from the environment and never writes it to settings.
- M3-003 owns the atomic task toggle and the dirty-buffer guard; M5-001/M5-003 provide
  projects and `app-git`.
- M5 gate: a real repo is linked and follow-ups resolve.

## Scope

In:

- `app-git`: `FollowUp` parsing for `https://github.com/{owner}/{repo}/issues/{n}` and
  `/pull/{n}` (also `http://`, trailing slash, `#issuecomment-…`); other hosts and note,
  commit and branch targets are recognised as unsupported, not errors.
- `Forge` trait with `resolve(&FollowUp) -> Result<FollowUpState, ForgeError>` where
  state is `open`, `closed` or `merged` plus title and updated time. GitHub
  implementation via `octocrab =0.54.7`; token from `SIC_GITHUB_TOKEN`, unauthenticated
  public reads allowed. Requests run off the UI thread with a timeout; errors name the
  link and never modify files.
- Command/action `followups::RefreshFollowUps` (default `ctrl-shift-f`): read all tasks
  with a `follow-up:`, group by repo, resolve each link once, and show the state in the
  project dashboard and Tasks/Agenda rows. A refresh with no token and a rate-limit
  response surfaces the reason.
- Auto-completion after a successful refresh: open (`todo`) tasks whose link is closed or
  merged are set to done through the existing atomic write path. Rules: only
  `todo -> done`; skip a note with unsaved changes or with bytes changed since it was
  read (stale offsets); one write per note; failures are reported and leave the note
  untouched. Cancelled and already-done tasks are never touched.
- Tests: link parsing and unsupported targets; a fake `Forge` drives display and
  auto-completion; only matching tasks change; bytes outside the checkbox are preserved;
  dirty and stale notes are refused; an API error writes nothing; a task without a
  follow-up is ignored.
- D-0029 records the GitHub-only trait, env-token policy, auto-completion rules and why
  GitLab/Gitea wait.
- Real evidence: a public GitHub repo and issue/PR; record the resolved states and the
  completed task bytes. A private-repo token run may be recorded with the token never
  printed.

Out:

- GitLab, Gitea, Forgejo, Bitbucket or enterprise hosts.
- Keyring storage, OAuth, periodic background refresh, webhooks or notifications.
- Comment/CI status, issue creation or writes to the forge.
- Resolving note, commit or branch follow-up targets; only the URL is shown.

## Acceptance criteria

- [x] GitHub issue and pull URLs parse; merged PRs and closed items are distinguished;
      non-GitHub and non-URL targets are reported as unsupported without failing the run.
- [x] A refresh shows each follow-up's state in the project dashboard and task rows.
- [x] Closed/merged follow-ups complete their `todo` tasks atomically; cancelled/done
      tasks, dirty notes and stale bytes are left untouched.
- [x] An API, auth or rate-limit error is shown and writes nothing.
- [x] A real GitHub follow-up resolves end to end.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-git
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m5-005-config SIC_GITHUB_TOKEN=... \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m5-005-vault
nix develop -c ./scripts/check.sh
```

Record the fixture follow-up URLs and observed states, the before/after task lines, the
failure cases, and the real GitHub run (URLs and result, no token).

## Log

- 2026-11-25 agent: cut from the PLAN M5 order as the forge follow-up task.
- 2026-11-26 agent: started on branch `task/M5-005-forge-follow-ups`.
- 2026-11-26 agent: added `FollowUp` parsing and the `Forge`/`GitHubForge` boundary in
  `app-git` using `octocrab = 0.54.9` with default features off and only
  `default-client`, `follow-redirect`, `rustls`, `rustls-ring` and `timeout`, so the
  default `jwt-aws-lc-rs` is not enabled. The client is built inside the forge's
  current-thread Tokio runtime because octocrab's default client registers with the
  reactor at build time. D-0029 records the policy.
- 2026-11-26 agent: the `followups::RefreshFollowUps` (`ctrl-shift-f`) action builds a
  throwaway index, deduplicates links, resolves them in the background, keys states by
  the raw `follow-up:` URL, shows open/closed/merged on task rows and board cards, and
  writes a sidebar summary. Completion re-reads each note, matches by start offset,
  title and todo state, rewrites only space bytes to `x`, writes once per note, skips
  dirty open notes and stale lines, and leaves files untouched on errors.
- 2026-11-26 agent: tests. `app-git` 9/9 plus the ignored network test: URL parsing
  (issues, pulls, trailing slash, fragment, query, unsupported targets) and a real
  anonymous GitHub run against `rust-lang/rust/issues/1` (closed) and
  `pull/166414` (merged). `app-ui` 72/72 adds a fake `Forge`: open/closed/merged rows,
  two closed tasks completed with the exact expected bytes, unsupported link counted,
  API errors leaving the file byte-identical, and a dirty note refusing completion; a
  helper test rejects non-space and out-of-range positions.
- 2026-11-26 agent: the full gate caught that the dependency-policy check treated
  `cargo tree -i aws-lc-sys` exiting 0 with "nothing to print" as presence; octocrab's
  disabled optional features remain in `Cargo.lock`. `scripts/check.sh` now greps the
  actual tree output, which still reports both banned crates correctly.
- 2026-11-26 agent: real X11 run against public GitHub with no token using a temp vault
  and the actual sic repository. `/tmp/opencode/m5-005-dashboard.png` shows
  `open PR ... follow-up open`, `unsupported ... #42` (no state), `[x] merged PR ...
  follow-up merged`, `[x] closed issue ... follow-up closed`, and the sidebar summary
  `3 follow-ups resolved · 2 tasks completed · 1 link unsupported`. The source file
  changed only the two checkbox bytes; open and unsupported lines stayed `[ ]`.
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy, 238 nextest tests (2
  skipped), doctests, machete, deny, audit and the corrected dependency policy.
  `cargo test -p app-git -- --ignored` passes the real GitHub test.

## Result

Tasks with GitHub issue or pull-request URLs now resolve through `Forge`, show an
open/closed/merged state on every task row and board card, and a sidebar summary reports
resolved, completed, unsupported and failed counts. Closed or merged links complete their
`todo` tasks in the source note: only the checkbox byte changes, each note is written at
most once, and dirty, stale or errored notes are left untouched. GitHub is read-only;
the token comes from `SIC_GITHUB_TOKEN` and public repositories work anonymously. D-0029
records the octocrab feature trim, token policy and completion rules.

Follow-ups: M6 moves the token into the OS keyring and adds remote sync; GitLab/Gitea,
periodic refresh, webhooks and forge writes remain later work. The M5 gate is met: a real
repository is linked and follow-ups resolve end to end.
