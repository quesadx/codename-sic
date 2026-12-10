# Quality ledger

- Round: 1
- Status: active
- Date: 2026-12-10
- Last gate: green (`./scripts/check.sh` on the M9-001 spike branch; main code unchanged)
- Commit: e5a5628

Run 1 followed the board's M9-001 todo instead of a quality item, per
`docs/QUALITY_ROUND.md`; no area is audited yet.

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
