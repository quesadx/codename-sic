---
id: M2-006
title: Live-preview editor spike
phase: M2
status: todo
depends_on: [M2-005]
branch: ""
---

## Goal

Decide how sic gets Obsidian-style live preview on top of the M2 editor. Build the
candidate, measure it against the alternatives, and leave an accepted decision plus a
concrete integration scope. No production behaviour change is required if every candidate
fails.

## Context

- Stack §4 (live-preview candidates), §14 risk 9, and the candidate table.
- Candidates: `zorite-editor` `0.11.7` (MIT, built on `gpui-pre ^0.3.12`) versus custom
  work on `gpui-kit`'s editor/`TextView`. `gpui-component`'s editor stays the raw mode.
- The spike must not disturb the exact `gpui-kit` pin or the save contract from M2-005.

## Scope

In:

- Build `zorite-editor` against `gpui-kit =0.11.0` in a scratch crate or a branch-local
  optional feature; do not merge a dependency that fails the licence gate or needs a
  `gpui-kit` change.
- Evaluate: compile time, resolved versions/duplicates, licence, API fit with load/save
  and dirty state, marker hiding/reveal on caret, wiki-links/tags/tables, IME/undo,
  scrolling and a large file (roughly 100 KB+).
- Compare with the smallest custom path: `TextView`-based preview that updates from the
  editor, and `gpui-kit`'s editor host if present.
- `docs/spikes/live-preview.md` with evidence and a go/no-go; accepted ADR naming the
  path and, if adopted, the exact pin.
- If the recommendation is no-go, name the smallest fallback that still gives v0.1 a
  preview, and keep the existing raw editor untouched.

Out:

- Shipping the preview (M2-007), maths/Mermaid rendering, plugin extension hooks.
- Changing `gpui-kit` or other stack pins.

## Acceptance criteria

- [ ] The candidate builds or its failure is recorded with the exact error and version.
- [ ] Licence, transitive dependencies and duplicate-crate impact are recorded.
- [ ] Real editing/save/dirty behaviour and large-file behaviour are observed, not assumed.
- [ ] ADR is accepted with a go/no-go and M2-007's scope.
- [ ] `./scripts/check.sh` stays green; the workspace pin set is unchanged unless adopted.
- [ ] Follow-ups are task files or explicit out-of-scope notes.

## Verification

```
nix develop -c ./scripts/check.sh
nix develop -c cargo tree -d
```

Record the spike commands and observations in `docs/spikes/live-preview.md`, and link it
from the log.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.

## Result

Filled when done: the decision, evidence, and follow-up IDs.
