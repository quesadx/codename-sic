# AGENTS.md — working on ksic

ksic is a local-first, keyboard-driven desktop workspace for Markdown notes, calendar,
tasks and projects, built in Rust on GPUI. The authoritative stack is
[stack_revision_2.md](stack_revision_2.md); product scope is
[docs/PRODUCT.md](docs/PRODUCT.md).

Mutable state — current phase, gates, next task — lives in [docs/PLAN.md](docs/PLAN.md)
and `./scripts/status.sh`. The rules below are durable.

## Read order

1. This file.
2. [docs/PLAN.md](docs/PLAN.md) — phases, gates, task selection.
3. Your task file in `docs/tasks/`.
4. Only the stack sections your task links (map in `docs/PLAN.md`).
5. Relevant decisions in `docs/decisions/`.

Do not read the whole stack spec by default. Do not re-litigate settled decisions.

## Where things live

| Crate | Owns |
|---|---|
| `app-core` | Vault/note I/O, frontmatter, Markdown and task parsing, SQLite + FTS index |
| `app-runtime` | Settings/keymap, paths, logging, file watching, index maintenance |
| `app-calendar` | `calcard`/`chrono` and `libdav` boundaries; vdir store, events, todos, ICS, CalDAV (dormant) |
| `app-projects` | Project registry (`.ksic/projects.json`), `.git` detection and project actions; never writes inside a project |
| `app-git` | Read-only `git2` snapshots |
| `app-sync` | `RemoteStore`, OpenDAL WebDAV, vault sync, keyring secrets (sync dormant; keyring still used for dormant remote-sync secrets) |
| `app-ui` | GPUI shell, views, editor, palette/keymap; desktop binary |
| `app-cli` | `ksic` binary (vault, search, secret commands) |

## Knowledge graph

`graphify-out/` (untracked) holds a generated map of the workspace: `graph.json`,
`GRAPH_REPORT.md`, `graph.html`. It is never a source of truth; files and code win.
Query it before broad greps (`graphify query "..."`, `graphify def NAME`,
`graphify callers NAME`). The git hooks rebuild it for code on commit, checkout, merge
and rebase. Doc edits are not hooked: a task that changes `AGENTS.md`, `docs/` or
`stack_revision_2.md` runs `/graphify . --update` before writing its Result.

## Non-negotiables

- Files are the source of truth; SQLite is a rebuildable index. The database must never
  be required to read a vault.
- Atomic writes: write a temp file in the same directory, sync, rename. Never silently
  delete or overwrite a user file; unresolvable conflicts become conflict copies.
- GPUI types live only in `app-ui`. Domain crates exchange `&str`/`String`/byte ranges.
  No `gpui-kit` or GPUI dependency outside `app-ui`.
- Exact pins (`=x.y.z`) are deliberate: `gpui-kit` 0.13.0, the `opendal-*` 0.59.5
  crates, `calcard` 0.3.14, `libdav` 0.11.2, the keyring stores 1.0.1. Never run
  `cargo update` on them; upgrades are dedicated tasks with a decision record.
- `vendor/zorite-editor/` is the pinned `zorite-editor 0.11.13` with two ksic patches:
  the gutter drag grip is hidden and the caret blinks. Re-apply its `PATCH.md` on a
  zorite bump; drop the vendor and the `[patch.crates-io]` entry when upstream covers both.
- `vendor/gpui-pre-wgpu/` is `gpui-pre-wgpu 0.3.16` with one patch: a Vulkan-only wgpu
  instance, GL only when Vulkan has no adapter (D-0050, `RAM.md`). Re-apply its `PATCH.md`
  on a `gpui-kit` bump.
- Rustls with `ring` only. `openssl-sys` and `aws-lc-sys` must not appear in `cargo tree`
  (`scripts/check.sh` enforces both).
- Permissive licences only (Apache-2.0, MIT, ISC, BSD, 0BSD, CC0, Unicode, OFL,
  Zlib). No GPL/AGPL/EUPL. Exceptions are scoped in `deny.toml` with their rationale; a
  new exception needs a decision record.
- No telemetry, no required account, no secrets in the repository or config files.
  Secrets resolve from the OS keyring, with environment variables as an explicit
  fallback only (D-0032); never log or print them.
- `jiff` for time in our crates; `chrono` types appear only across the `calcard`
  boundary inside `app-calendar`.
- `app-git` stays read-only; network and git writes go through the user's `git` CLI
  (D-0028).
- Remote sync (WebDAV/Nextcloud, Google Drive, CalDAV) is dormant until after v1
  (D-0034): the code and tests stay, but no app setting, command, keybinding or UI may
  call it.
- `unsafe` is forbidden in our crates.

## Environment (NixOS)

Local work runs inside the dev shell:

```
nix develop
# non-interactive:
nix develop -c cargo test --workspace
```

The shell provides Rust 1.100.0 (see `rust-toolchain.toml`), cargo-nextest, cargo-deny,
and the GPUI native libraries. Do not install a separate rustup toolchain.

Quality gate: `nix develop -c ./scripts/check.sh` must pass before a task is done.

CI runs the same check on Ubuntu, macOS and Windows. Keep platform-specific code behind
`cfg` and do not assume the Linux/Wayland host.

UI evidence on this GNOME/Wayland host: `grim` and the Shell screenshot DBus call are
blocked. Run the app under a private nested Xephyr display, one per session, so parallel
agents never share window focus or screenshots; the recipe is in
[README.md](README.md#ui-testing). If it will not start after a couple of tries, do not
block: keep polishing with tests and logs and record the skipped UI evidence. Wayland
runs are verified by process liveness and logs. Details: `docs/spikes/gpui-smoke.md`.

## Task workflow (every session)

1. Pick a task: the user names one, or take the lowest `todo` in the current phase whose
   `depends_on` entries are `done`. `./scripts/status.sh` shows the board. If the phase
   has no `todo`, write the next phase's task files from PLAN (one phase ahead) first.
2. Create branch `task/<ID>-<slug>`, set `status: doing` and `branch:` in the task file.
   Commit `"<ID>: start"`.
3. Do only that task's scope. If you find unrelated work, create a new task file with
   `status: todo`; do not expand scope.
4. Run the verification commands. For UI work, launch the app on the Linux/Wayland
   desktop and record what you saw.
5. Tick acceptance boxes, add dated Log entries and a Result section. Set
   `status: done` or `status: blocked`. If the task closes a phase gate, update the
   status line and gate text in `docs/PLAN.md`.
6. `git rebase main`, run the full check, then `git switch main && git merge --ff-only
   task/...`, `git push origin main`, and delete the branch.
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
- `origin` is GitHub and `main` tracks it. Push after the ff-only merge; a red branch is
  never merged.

## Code conventions

- Rust 2024, rustfmt defaults, clippy `-D warnings`.
- `thiserror` in libraries, `anyhow` at binary/app edges.
- No `unwrap`/`expect` in library code outside tests; return errors with context.
- Tests live next to code or in `tests/`. Parsers, frontmatter round-trips, recurrence
  and sync merges get proptest coverage. UI view-models get `#[gpui_kit::test]` where
  possible.
- New crates use the `app-*` names and join the workspace; add one only when a task
  needs it.
- Comment the why, not the what. Mark deliberate limits with
  `shortcut: <limit>, upgrade when <condition>`.

## UI conventions

Visual tokens, type and the flat, square, one-accent world live in
[docs/DESIGN.md](docs/DESIGN.md). These behavior rules are binding for `app-ui` dialogs:

- **Dialogs.** Window-scoped decisions use `gpui-kit`'s `Dialog` through
  `app-ui/src/shell/dialogs.rs`: 32 rem wide, 4.5 rem from the window top, popover
  fill, square, `DialogEntrance::None`. One title names the object and decision; the
  body adds only the consequence. The footer puts the destructive result (danger) alone
  at the leading edge, then `Cancel` (ghost) and the primary result (primary) at the
  trailing edge. Enter commits the primary; Escape and the backdrop cancel; focus
  returns where it came from.
- **Unsaved changes.** Close, quit and dirty replace share the one Save / Discard /
  Cancel dialog; a flow owns a state flag and never stacks a second dialog.
- **Copy.** Sentence case. Name the result on buttons (`Save`, `Discard`, `Delete`),
  never `Yes` or `OK` for a decision. Titles name the object; bodies say only what
  changes.
- **One-line entry stays in the palette** (new note/folder/project, rename, capture,
  ICS path): top-aligned command surface, Enter commits, Escape cancels, errors in its
  footer. Do not turn these into dialogs.
- **Pane-scoped forms** (the calendar event form) follow the same width, title style,
  footer order and button variants, but keep their pane backdrop and do not dismiss on
  backdrop click, because that would drop a draft.
- **Native dialogs** (the vault folder picker) are platform-owned; never restyle them.

## Definition of done

- Acceptance criteria met and evidenced in the task log.
- `./scripts/check.sh` green.
- No out-of-scope changes, no TODO placeholders, no new warnings.
- Task file says `done` with a Result section and follow-ups linked.
- New decisions recorded, or the task marked `blocked` with what is needed.

## Session prompt

"Read AGENTS.md and docs/PLAN.md. Do task <ID> (or the next todo in phase Mx).
Follow the task workflow and stop at done or blocked."
