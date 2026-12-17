---
id: M39-002
title: Index concurrent first opens test is flaky
phase: M39
status: done
depends_on: []
branch: task/fix-main-ci
---

## Goal

`app-core` `index::tests::concurrent_first_opens_do_not_report_a_locked_database` passes
every run.

## Context

Found during M39-001: run alone it fails about half the time on `main` and on the
branch (`open: Sql(SqliteFailure(DatabaseBusy, "database is locked"))`). The full gate
passes because nextest's timing differs. `Index::from_connection` in
`app-core/src/index.rs`: the busy timeout and WAL switch run before the in-process
migration mutex, so eight first opens race the journal-mode change.

## Scope

In: make concurrent first opens wait instead of failing (for example take the mutex
before the WAL switch, or retry a busy WAL switch).

Out: cross-process locking beyond what the existing retry covers.

## Acceptance criteria

- [x] 50 isolated runs of the test pass.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c bash -c 'for i in $(seq 50); do cargo test -q -p app-core --lib concurrent_first_opens || exit 1; done'
```

## Log

- 2026-12-16 agent: moved the in-process mutex in `Index::from_connection` ahead of the
  WAL switch, so concurrent first opens queue instead of racing the journal-mode change.

## Result

Fixed: 50 isolated runs of the test pass; `./scripts/check.sh` green.
