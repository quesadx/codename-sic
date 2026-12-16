---
id: M32-003
title: Capture title of a lone backslash does not read back
phase: M32
status: done
depends_on: []
branch: ""
---

## Goal

A captured task whose title is a lone `\` reads back with the same title, so the
`parsing_is_deterministic_and_the_task_text_reads_back_the_same` proptest cannot fail on
it.

## Context

Found by `scripts/check.sh` during M32-002 (unrelated change): proptest's minimal failing
input is `"* \\"` (the line `* \`). `parsed` gives the title `\`; parsing `task_text()`
again gives an empty title, because a line starting with `\` reads as an escaped,
token-free line. `app-core/src/capture.rs`, test at about line 930.

## Scope

In: make `task_text` round-trip a title that starts with `\`, or narrow the property
if a leading `\` title is not meant to round-trip; add the case to
`app-core/proptest-regressions/capture.txt`.

Out: other capture syntax.

## Acceptance criteria

- [ ] `"* \\"` round-trips or the property states why it cannot.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core capture
```

## Log

- 2026-12-16 agent: withdrawn; M39-001 removed capture and its parser.

## Result

Withdrawn, nothing to fix: the capture grammar no longer exists (D-0064).
