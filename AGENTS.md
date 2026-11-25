# AGENTS.md — working on sic

sic is a local-first, keyboard-driven desktop workspace for Markdown notes, calendar,
tasks and projects, built in Rust on GPUI. The authoritative stack is
[stack_revision_2.md](stack_revision_2.md); product scope is
[docs/PRODUCT.md](docs/PRODUCT.md).

## Read order

1. This file.
2. [docs/PLAN.md](docs/PLAN.md) — phases, gates, task selection.
3. Your task file in `docs/tasks/`.
4. Only the stack sections your task links (map in `docs/PLAN.md`).
5. Relevant decisions in `docs/decisions/`.

Do not read the whole stack spec by default. Do not re-litigate settled decisions.

## Non-negotiables

- Files are the source of truth; SQLite is a rebuildable index. The database must never
  be required to read a vault.
- Atomic writes: write a temp file in the same directory, sync, rename. Never silently
  delete or overwrite a user file; unresolvable conflicts become conflict copies.
- GPUI types live only in `app-ui`. Domain crates exchange `&str`/`String`/byte ranges.
  No `gpui` dependency outside `app-ui`.
- Exact-pin `gpui-kit` (`=0.11.0`), `gpui-pre` and OpenDAL. Never run `cargo update` on
  them; upgrades are dedicated tasks with a decision record.
- Rustls with `ring` only. `openssl-sys` and `aws-lc-sys` must not appear in `cargo tree`.
- Permissive licences only (Apache-2.0, MIT, ISC, BSD, 0BSD, CC0, Unicode, OFL,
  Zlib). No GPL/AGPL/EUPL. The only exceptions are three unmodified MPL-2.0 crates
  pulled by GPUI (D-0004); new dependencies need a decision record.
- No telemetry, no required account, no secrets in the repository or config files.
- `jiff` for time outside `app-calendar`; `chrono` only inside `app-calendar` at the
  `calcard` boundary.
- `unsafe` is forbidden in our crates.

## Environment (NixOS)

Everything runs inside the dev shell:

```
nix develop
# non-interactive:
nix develop -c cargo test --workspace
```

The shell provides Rust 1.99.1 (see `rust-toolchain.toml`), cargo-nextest, cargo-deny,
and the GPUI native libraries. Do not install a separate rustup toolchain.

Quality gate: `nix develop -c ./scripts/check.sh` must pass before a task is done.

UI evidence on this GNOME/Wayland host: `grim` and the Shell screenshot DBus call are
blocked. For a screenshot or real key injection, run the app under X11
(`env -u WAYLAND_DISPLAY`), use `xdotool search --name '^sic$'` and
`xdotool key --window <client-id> ...`, and capture with
`nix shell nixpkgs#imagemagick -c import -window <frame-id> /tmp/sic.png`. Wayland runs
are verified by process liveness and logs. Details: `docs/spikes/gpui-smoke.md`.

## Task workflow (every session)

1. Pick a task: the user names one, or take the first `todo` in the current phase whose
   `depends_on` entries are `done` (lowest ID). `./scripts/status.sh` shows the board.
2. Create branch `task/<ID>-<slug>`, set `status: doing` and `branch:` in the task file.
   Commit `"<ID>: start"`.
3. Do only that task's scope. If you find unrelated work, create a new task file with
   `status: todo`; do not expand scope.
4. Run the verification commands. For UI work, launch the app on the Linux/Wayland
   desktop and record what you saw.
5. Tick acceptance boxes, add dated Log entries and a Result section. Set
   `status: done` or `status: blocked`.
6. `git rebase main`, run the full check, then `git switch main && git merge --ff-only
   task/...`, and delete the branch.
7. Report: task ID, what changed, verification evidence, next task.

If a change would alter the stack, stop and write a `proposed` ADR in
`docs/decisions/`; ask the user. Do not silently deviate.

Parallel sessions: use `git worktree` (or OpenCode worktrees), one task per worktree.
Never run two agents in the same working tree.

## Git rules

- `main` is always green. Never commit directly to `main` except the initial bootstrap
  or an explicit docs-only change requested by the user.
- One short-lived branch per task. Commit often; messages start with the task ID, e.g.
  `M1-003: index headings and links`.
- No force-push, no history rewrite, no secrets, no generated vault databases, no
  binaries over ~1 MB.
- `Cargo.lock` is committed. Pins change only in dedicated upgrade tasks.
- If a remote exists later, task branches become PRs; a red branch is never merged.

## Code conventions

- Rust 2024, rustfmt defaults, clippy `-D warnings`.
- `thiserror` in libraries, `anyhow` at binary/app edges.
- No `unwrap`/`expect` in library code outside tests; return errors with context.
- Tests live next to code or in `tests/`. Parsers, frontmatter round-trips, recurrence
  and sync merges get proptest coverage. UI view-models get `#[gpui::test]` where possible.
- New crates use the `app-*` names and join the workspace; add one only when a task
  needs it.
- Comment the why, not the what. Mark deliberate limits with
  `shortcut: <limit>, upgrade when <condition>`.

## Definition of done

- Acceptance criteria met and evidenced in the task log.
- `./scripts/check.sh` green.
- No out-of-scope changes, no TODO placeholders, no new warnings.
- Task file says `done` with a Result section and follow-ups linked.
- New decisions recorded, or the task marked `blocked` with what is needed.

## Session prompt

"Read AGENTS.md and docs/PLAN.md. Do task <ID> (or the next todo in phase Mx).
Follow the task workflow and stop at done or blocked."
