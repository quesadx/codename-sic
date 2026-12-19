---
id: M59-001
title: Scenario harness (the head-to-head was dropped)
phase: M59
status: done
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

Rescoped on 2026-12-19 by the user: no benchmarking of other apps, only maximising our own
numbers. The competitor items are void; the rest stands.

- [x] `scripts/compare.sh` runs end to end on this host and is documented (ksic by default).
- [x] PERFORMANCE.md has the run with the raw medians of 5 (Run 23).
- [x] ~~README table updated~~ void: the README makes no comparative claim; no headline moved.
- [x] ~~A follow-up task for each metric ksic does not lead~~ void; follow-ups for what the run found: [M61-014](M61-014-editor-page-up-down.md), and log lines in M61-001 and M61-009.
- [x] `./scripts/check.sh` passes.

## Verification

```
scripts/compare.sh 5
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-19 agent: built `scripts/compare.sh` + `compare.py`. Smoke runs found three harness
  traps, now fixed: each `wtype` process needs a 300 ms head start or the first key is lost;
  an app pointed at the fixture vault writes `.ksic/` into it (the script now checks); VS Code
  1.148 focuses a Copilot chat unless `chat.disableAIFeatures` is set (a Return there started
  a GitHub sign-in in the private sway; nothing was submitted, no account involved).
- 2026-12-19 user: drop the head-to-head, "just maximize". Competitor smoke runs (VS Code
  1.148.0, Zed 1.30.2) kept no numbers. AGENTS.md, PLAN and the M61 tasks lose the competitor
  budgets and claims rule; budgets are now "beat today's number".
- 2026-12-19 agent: `scripts/compare.sh 5`, ksic only: Run 23. The open-1-MB-note settle time
  read the 3 s cap, so `settled()` now reports unverified when the screen is still changing at the end.

## Result

Scope changed by the user mid-task: no competitor comparison. Delivered: a documented
scenario harness (typing, caret movement, search, 1 MB note memory, idle CPU and wake-ups,
whole process tree), a ksic baseline on a 5,000-note vault (PERFORMANCE.md Run 23), official
sources for the method, and three findings: Page Up/Down missing (M61-014), +65 MB for a
1 MB note (M61-009), ~4 ms CPU per typed character in a 200 KB note (M61-001). Not done:
a re-run after the last harness edit (`settled()` cap rule); the open-note settle time is
unmeasured. Next: M61-001.
