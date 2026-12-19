# D-0072: Nextcloud is not planned; the web build stays, sync is open

- Status: accepted
- Date: 2026-12-19
- Task: M58-002

## Context

D-0058 tied the browser build to Nextcloud (a Nextcloud vault, a `ksic serve` proxy,
desktop Nextcloud sync). The user no longer wants Nextcloud in the plan. What D-0058 built
is independent of it: the `app_core::fs` seam, the `app-web` entry and the wasm build
(M34-001 to M34-004, M34-008).

## Decision

- **Kept:** the `app_core::fs` seam, `app-web`, the wasm check in `scripts/check.sh` and
  `run-web`. The web build is planned work.
- **Withdrawn from the plan:** Nextcloud as the vault backend, `ksic serve` and its
  Nextcloud proxy (M34-006), and desktop Nextcloud sync (M34-007). Their task files and
  the `app-sync` WebDAV code stay, unscheduled.
- **Sync is possible, not decided.** If sync returns, its backend is chosen by a new
  decision; WebDAV is one candidate, not a commitment. Until then all remote sync is
  dormant under D-0034, WebDAV included, so no setting, command, keybinding or UI may call it.
- **Web vault storage is open.** M34-005 must be re-scoped (no Nextcloud, no credentials
  form) before work starts. The browser vault is in memory until then.

## Consequences

D-0058 is superseded for its Nextcloud, proxy, credential and desktop-sync clauses; its file
seam and web entry clauses stand. AGENTS.md no longer says WebDAV is live.
