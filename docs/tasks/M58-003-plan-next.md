---
id: M58-003
title: Plan the next batch from the user's choices
phase: M58
status: done
depends_on: [M58-002]
branch: task/M58-003-plan-next
---

## Goal

PLAN "Next" holds the work the user chose on 2026-12-19, each with a task file.

## Scope

In: task files M59-001 to M59-004 and M60-001, M60-002; PLAN; M34-005 shelved; D-0072
wording for the web demo. Out: starting any of them.

## Acceptance

- [x] Each chosen item has a `todo` task file with goal, scope and acceptance.
- [x] PLAN "Next" lists them in order; unchosen open tasks are listed as not chosen.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-19 agent: the user chose performance against big apps, the MCP server, Garden
  export, PDF quote-to-note, Windows and macOS builds; the web build stays a demo; no sync.
  They did not choose among the existing open tasks, so those stay as they are.

## Result

Six task files written. Nothing started.
