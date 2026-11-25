---
id: M2-002
title: Vault open and note list
phase: M2
status: doing
depends_on: [M2-001, M1-002]
branch: task/M2-002-vault-notes
---

## Goal

Open a vault from the app, list its Markdown notes in the sidebar, and keep selection
state so the next task can show a note. Vault files stay the source of truth; the index
is not required to browse.

## Context

- Stack §1 rule 1 (files are truth), §5 (vault walking), §13 (app-ui/app-core split).
- `Vault::open` / `Vault::list_notes` in `app-core/src/vault.rs`; D-0006.
- No settings yet: the vault path arrives as an argument, settings persistence is M2-007.

## Scope

In:

- `app-ui [VAULT]` argument (optional); with no argument the shell keeps its empty state.
- Open through `Vault::open`; list sorted notes through `Vault::list_notes`, read on the
  UI thread at startup/reload only (small vaults; no index).
- Sidebar list: path, selected-row highlight, scrolls when long; status bar shows vault
  name and note count.
- Up/down move the selection, Home/End jump, clicking a row selects it.
- Errors (missing path, not a directory, unreadable walk) render inline in the sidebar or
  status bar and leave the app usable; no panic, no exit.
- Headless tests with a temp vault: nested/sorted listing, selection movement, empty and
  missing vault states.

Out:

- File picker/recent vaults, settings, index-backed search, editing/opening a note body.
- File watching and refresh on external changes (M2-003 adds an explicit reload command).

## Acceptance criteria

- [ ] `cargo run -p app-ui -- <fixture>` lists the fixture notes sorted in the sidebar.
- [ ] Arrow keys and clicks change the selection; the status bar shows the count.
- [ ] A missing vault path shows an actionable message and the app keeps running.
- [ ] Headless tests cover the temp-vault list, selection and error state.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the fixture contents, the rendered list, and selection changes in the log.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
