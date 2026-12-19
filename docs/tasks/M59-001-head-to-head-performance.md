---
id: M59-001
title: Head-to-head performance against big note apps
phase: M59
status: doing
depends_on: []
branch: task/M59-001-head-to-head-performance
---

## Goal

ksic's speed and memory are measured against the apps people actually use (Obsidian,
Logseq, VS Code with a Markdown folder, Zed), on the same vault and host, by a method
anyone can rerun. Every metric where ksic is not first becomes its own performance task.
Performance can always be better; this task finds where.

## Context

Step 1 of the ultra performance campaign (M61, see PLAN): its harness and numbers set the
budget for every M61 task.

`docs/PERFORMANCE.md` (Runs 1 to 22, `scripts/perf.sh`), `docs/RAM.md`. Own numbers today:
61 ms to first frame, 9.9 MB idle. No competitor numbers exist; do not estimate any.

## Scope

In:

- A fixed vault fixture (the 5,000-note vault from M8-008 plus the example vault) and a
  metric list: cold start to first interactive frame, idle memory, memory after opening a
  1 MB note, opening a note, keystroke latency in a 200 KB note, full-text search over
  5,000 notes, scroll frame time, and CPU time and wake-ups for the scripted scenarios of M61-001 (part 2).
- `scripts/compare.sh`: runs each app under the same private session, records the numbers;
  apps that are unfree or absent are skipped with a note, never guessed.
- A PERFORMANCE.md run with the table, the host, versions and method, and a README table
  that states only what was measured.
- One new task file per metric where ksic is behind or within 20% of the best.

Claims rule: the README may say "fastest to open", "lightest on RAM" or "lightest on CPU"
only for a metric where ksic beat every competitor that was measured, naming the host and
versions; otherwise it states the numbers and nothing more.

Out: the optimisations themselves (follow-up tasks); any claim without a measurement.

## Acceptance criteria

- [ ] `scripts/compare.sh` runs end to end on this host and is documented.
- [ ] PERFORMANCE.md has the run with versions and raw medians of 5.
- [ ] README table updated with measured values only; each "fastest/lightest" line follows the claims rule.
- [ ] A follow-up `todo` task exists for each metric ksic does not lead.
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/compare.sh 5
nix develop -c ./scripts/check.sh
```

## Log

## Result
