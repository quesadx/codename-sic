---
id: M5-005
title: Forge follow-up resolution
phase: M5
status: todo
depends_on: [M5-001, M5-003]
branch: ""
---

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
- Command/action `follow-ups::RefreshFollowUps` (default `ctrl-shift-f`): read all tasks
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

- [ ] GitHub issue and pull URLs parse; merged PRs and closed items are distinguished;
      non-GitHub and non-URL targets are reported as unsupported without failing the run.
- [ ] A refresh shows each follow-up's state in the project dashboard and task rows.
- [ ] Closed/merged follow-ups complete their `todo` tasks atomically; cancelled/done
      tasks, dirty notes and stale bytes are left untouched.
- [ ] An API, auth or rate-limit error is shown and writes nothing.
- [ ] A real GitHub follow-up resolves end to end.
- [ ] `./scripts/check.sh` passes.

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

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
