---
id: M9-002
title: gpui-kit 0.13 and Rust 1.100 upgrade
phase: M9
status: done
depends_on: [M9-001]
branch: task/M9-002-gpui-kit-upgrade
---

## Goal

Land the platform upgrade required by Live Preview as a green, behaviour-preserving
change: Rust 1.100, `gpui-kit =0.13.0`, `gpui-pre 0.3.16`, the Nix dev shell and CI.
No zorite yet; M9-003 adds the editor.

## Context

- M9-001 is the gate. Do not start this task until its ADR says go and it flips this
  task to `todo`. If the spike says no-go, leave this task blocked and do not change the
  pins.
- The spike has the exact migration diff and breaking-change list. Known 0.13 changes
  include asynchronous `open_window`, dialog ids, new `TextMark`/`BlockNode` fields,
  tree-sitter 0.27 and `InputMode` extras; the spike will name the actual compile
  failures.
- Current stack: Rust 1.99.1, `gpui-kit =0.11.0`, `gpui-pre 0.3.14`. AGENTS.md lists the
  exact pins as deliberate; `stack_revision_2.md` §2/§3/§4 and risk 9 describe the
  toolchain and GPUI route. The accepted ADR must be reflected there.
- CI runs Ubuntu, macOS and Windows; the Rust 1.100 toolchain must be available there,
  and the Nix dev shell must match `rust-toolchain.toml`.

## Scope

In:

- Apply the spike's upgrade diff on a task branch:
  - `rust-toolchain.toml` to the 1.100.x version the spike proved; `Cargo.toml`
    `rust-version` to match;
  - `gpui-kit = "=0.13.0"` in `app-ui/Cargo.toml` (and test-support), regenerate and
    commit `Cargo.lock`;
  - `flake.nix`/dev shell Rust and library inputs, plus CI workflow toolchain pins;
  - the app-ui API migration for the 0.13 breaking changes, with no intended user-facing
    behaviour change.
- Keep the exact `gpui-pre 0.3.16` graph; do not add zorite here.
- Update `AGENTS.md`'s exact-pin list/rule if the pin text changes, and update
  `stack_revision_2.md` §2/§3/§4 and risk 9 with the new toolchain and GPUI version.
- Accept the M9-001 ADR (or record the upgrade decision in D-0012/D-0035) and link it
  from the task.
- Run the full quality gate, the platform-specific tests that can run locally, a real
  X11 UI smoke and `nix build .#` if the packaging path still works.
- Record any dependency/licence changes; no `openssl-sys`/`aws-lc-sys`, no new
  duplicate crate names, only permissive licences.

Out:

- Zorite, Live Preview, editor behavior or link changes (M9-003/004).
- Tabs (M8); this task must stay mergeable independently.
- Unrelated UI polish or feature changes.

## Acceptance criteria

- [x] Rust 1.100.x, `gpui-kit 0.13.0` and `gpui-pre 0.3.16` are exact pinned; no forked
      or patched crate is used.
- [x] The app builds and `./scripts/check.sh` passes; CI toolchain/Nix inputs match.
- [x] `cargo tree -d`, `cargo deny` and `cargo audit` results are recorded; no
      `openssl-sys`/`aws-lc-sys`, no forbidden licence.
- [x] A real UI smoke on this host opens the vault and edits/saves a note with no
      behaviour change.
- [x] ADR is accepted; `AGENTS.md`, `docs/PLAN.md` and the stack spec pin/risk text are
      updated.
- [x] No zorite dependency is added in this task.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
nix develop -c cargo tree -d
nix develop -c cargo deny check
SIC_CONFIG_DIR=/tmp/opencode/sic-m9-002-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m9-002-vault
```

Record the exact versions, check output, UI smoke and packaging result.

## Log

- 2026-12-08 agent: cut as the upgrade landing task. Blocked until M9-001 says go; the
  spike branch is not merged.
- 2026-12-10 agent: M9-001 says go, so the quality round took this board todo first.
  Landed the spike's platform diff without zorite: toolchain, workspace `rust-version`,
  `gpui-kit =0.13.0`, lockfile, `rustPackages_1_100` flake inputs, CI, async
  `open_window` and the test fixture, `BSL-1.0` in `deny.toml`. Checked out the proven
  files from `task/M9-001-live-preview-spike`, removed the zorite line and the
  spike-only example; `Cargo.lock` pruned exactly `zorite-editor`, `zorite-markdown` and
  `gpui-bidi`.
- 2026-12-10 agent: `./scripts/check.sh` green: 501 tests passed, 3 skipped; doctests,
  `cargo machete`, `cargo deny` and `cargo audit` pass (10 allowed unmaintained
  warnings). `cargo tree -d` has no duplicate `gpui-pre`; no `openssl-sys` or
  `aws-lc-sys` in the tree. X11 smoke opened the vault, opened `Smoke.md` with `ctrl-p`,
  typed into the note and saved with `ctrl-s`; the file on disk changed. `nix build .#`
  passed (exit 0), so the `rustPackages_1_100` packaging path still works.

## Result

**Done on 2026-12-10.** Branch `task/M9-002-gpui-kit-upgrade`.

Versions: Rust 1.100.0, cargo 1.100.0, `gpui-kit 0.13.0`, `gpui-pre 0.3.16`,
`gpui-component 0.13.0`. No zorite dependency, no fork or patch. The flake pins the
`rustPackages_1_100` attrs and nixpkgs `f13cc2263db2091fb4650f8029eb334455cbde33`; CI
uses toolchain 1.100.0.

The only app change 0.13 required is the asynchronous `gpui_kit::open_window` call in
`app-ui/src/lib.rs` and the `TestAppContext::open_window` fixture in
`app-ui/src/shell/tests.rs`; `TextMark`/`BlockNode`, tree-sitter and `InputMode` needed
no app change.

Evidence: gate log `/tmp/opencode/m9-002-gate.log` (501 passed, 3 skipped, exit 0);
`cargo tree -d` log `/tmp/opencode/m9-002-tree-dup.txt` (no duplicate GPUI, none of
`openssl-sys`/`aws-lc-sys`); UI log and screenshot `/tmp/opencode/m9-002-ui.png`
(untracked). [D-0035](../decisions/0035-live-preview-editor.md) is accepted; AGENTS,
PLAN, README, PERFORMANCE and the stack spec carry the new pins. `nix build .#` passed
(exit 0; log `/tmp/opencode/m9-002-nix-build.log`).

Next: M9-003 is `todo`; M9-004 stays blocked until it is done.
