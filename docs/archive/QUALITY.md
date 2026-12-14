# Quality ledger

- Round: 1
- Status: active
- Date: 2026-12-13
- Last gate: green (`./scripts/check.sh` on `main`)
- Commit: 64fcb71

No area has been audited. The board's todo work ran first (M9 to M24, then the hardening
plan in `docs/archive/plans/hardening.md`), so the quality round never got a turn. The next run
starts the audit with the first unaudited area. The hardening plan closed known gaps in
app-ui (keyboard access, UI-thread reads) but is not a sign-off of any area.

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
