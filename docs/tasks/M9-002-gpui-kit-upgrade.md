---
id: M9-002
title: gpui-kit 0.13 and Rust 1.100 upgrade
phase: M9
status: doing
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

- [ ] Rust 1.100.x, `gpui-kit 0.13.0` and `gpui-pre 0.3.16` are exact pinned; no forked
      or patched crate is used.
- [ ] The app builds and `./scripts/check.sh` passes; CI toolchain/Nix inputs match.
- [ ] `cargo tree -d`, `cargo deny` and `cargo audit` results are recorded; no
      `openssl-sys`/`aws-lc-sys`, no forbidden licence.
- [ ] A real UI smoke on this host opens the vault and edits/saves a note with no
      behaviour change.
- [ ] ADR is accepted; `AGENTS.md`, `docs/PLAN.md` and the stack spec pin/risk text are
      updated.
- [ ] No zorite dependency is added in this task.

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

## Result

Not started.
