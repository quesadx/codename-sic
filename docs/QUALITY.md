# Quality ledger

- Round: 1
- Status: active
- Date: 2026-12-10
- Last gate: green (`./scripts/check.sh` on `task/M9-003-live-editor-core`, 505 passed,
  3 skipped)
- Commit: 51f9d17

Run 1 followed the board's M9-001 todo instead of a quality item, per
`docs/QUALITY_ROUND.md`; no area is audited yet. Run 2 followed the board's M9-002 todo
(M9-001 done) and landed the platform upgrade; still no area audited. Run 3 followed the
board's M9-003 todo after M9-002: the note editor is now zorite Live Preview with
per-tab Live/Source/Reading modes; M9-004 is unblocked. No quality area is audited yet.

| Area | State | Evidence | Known limits |
|---|---|---|---|
| app-core (vault, frontmatter, markdown, index, watcher) | unaudited | — | — |
| app-runtime | unaudited | — | — |
| app-calendar | unaudited | — | — |
| app-projects | unaudited | — | — |
| app-git | unaudited | — | — |
| app-sync (dormant: compile/tests only) | unaudited | — | — |
| app-ui (shell, editor, tabs, tree, calendar, projects, tasks, palette) | unaudited | — | — |
| app-cli | unaudited | — | — |
| docs/decisions/product | unaudited | — | — |
| cross-cutting (atomic writes, error handling, secrets, scale) | unaudited | — | — |
