---
id: M31-001
title: Docs cleanup
phase: M31
status: done
depends_on: []
branch: "task/M31-001-docs-cleanup"
---

## Goal

Few docs, each with one job, so the next developer finds the current truth fast.
Requested by the user: the docs were scattered, the plan repeated every task, and the stack
spec described crates that no longer exist.

## Scope

In: move finished plans, spikes, the stale stack survey and the unused quality round to
`docs/archive/`; move `PERFORMANCE.md` and `RAM.md` into `docs/`; rewrite every relative
link that pointed at a moved file; a short PLAN; a new ARCHITECTURE that describes the
code as it is; a decisions index; AGENTS, PRODUCT and README pointing at the new layout.

Out: rewriting historical task or decision text; any code change.

## Acceptance criteria

- [x] Root holds only README.md and AGENTS.md as docs.
- [x] `docs/ARCHITECTURE.md` covers crates, dependencies, on-disk layout, main flows,
      pins and patches, checked against the code.
- [x] `docs/PLAN.md` says where we are, what is next, how work is done and one row per
      finished phase.
- [x] `docs/decisions/README.md` lists every ADR with its status and amendments.
- [x] No relative Markdown link broken by the moves.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: plan agreed with the user (PERFORMANCE/RAM stay live in `docs/`).
  Moves done with `git mv` after a script rewrote each relative link against its new
  location (46 files). A link scan finds the same 13 unresolved links as before, all
  example links inside task and fixture text; none points at a moved file.
- 2026-12-14: ARCHITECTURE written from the crates' manifests, module docs,
  `app-runtime/src/paths.rs`, `config.rs`, `workspace.rs` and `app-ui/src/lib.rs`.
  Decisions index generated from each ADR's `Status:` and `Amends:` lines.

## Result

Docs are now README and AGENTS at the root; PLAN, ARCHITECTURE, PRODUCT, DESIGN,
RELEASE, PERFORMANCE and RAM in `docs/`; decisions and tasks as the record; everything
finished in `docs/archive/`. PLAN went from 559 to about 80 lines; the 285-line stack
survey is replaced by a 130-line architecture that matches the code.
