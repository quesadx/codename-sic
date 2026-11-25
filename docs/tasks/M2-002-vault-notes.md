---
id: M2-002
title: Vault open and note list
phase: M2
status: done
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

- [x] `cargo run -p app-ui -- <fixture>` lists the fixture notes sorted in the sidebar.
- [x] Arrow keys and clicks change the selection; the status bar shows the count.
- [x] A missing vault path shows an actionable message and the app keeps running.
- [x] Headless tests cover the temp-vault list, selection and error state.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the fixture contents, the rendered list, and selection changes in the log.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.
- 2026-11-25 agent: branch `task/M2-002-vault-notes`; started.
- 2026-11-25 agent: `app-ui` now takes an optional vault path, opens it with
  `Vault::open`, lists sorted notes with `Vault::list_notes` at startup, and keeps
  `name`, `notes` and `selected` in the shell. The sidebar renders `/`-separated paths
  in a scrollable column with a selected-row background and click selection; the root
  focus handles Up/Down/Home/End. The status bar shows `vault · N notes` (left) and the
  version (right). Open and walk errors render in the sidebar with a hint and leave the
  shell usable. `app-core` is now an `app-ui` dependency; `tempfile` is a dev-only one.
- 2026-11-25 agent: `cargo test -p app-ui` passes 6/6, including the new
  `lists_a_temp_vault_sorted`, `selection_moves_with_keys_and_clicks`,
  `empty_vault_has_no_selection` and `missing_vault_shows_an_error_and_stays_usable`.
  The sorted test uses `zeta.md`, `alpha.md`, `folder/beta.md` and expects
  `alpha.md`, `folder/beta.md`, `zeta.md`; the selection test checks Down, End, Home,
  Up clamping and a click.
- 2026-11-25 agent: `/tmp/sic-fixture` held `alpha.md`, `folder/beta.md`, `zeta.md` and
  `notes.txt`. `SIC_STATE_DIR=... timeout 45 cargo run -p app-ui -- /tmp/sic-fixture`
  stayed alive until the timeout (exit 124) and wrote the startup line; a Wayland run is
  verified by liveness and logs. Under X11 the frame shows the three notes sorted with
  `alpha.md` highlighted, `No note open` in the content pane, and
  `sic-fixture · 3 notes` / `sic 0.0.0` in the status bar. A run with
  `/tmp/sic-fixture-missing` shows the red `vault does not exist: ...` message, the
  `Pass a vault folder as the first argument.` hint, and a usable shell.
  `end.png` from the same session shows `zeta.md` selected after `xdotool key End`, so
  the native key path fired at least once; repeated synthetic arrow clicks/keys under
  XWayland were unreliable on this host, so selection and click behaviour is evidenced
  by the headless tests above.
- 2026-11-25 agent: `./scripts/check.sh` passes (fmt, clippy, nextest, doctests,
  machete, deny, audit, dependency policy).

## Result

`app-ui [VAULT]` now opens a real vault and shows its sorted Markdown notes in the
scrollable sidebar, with Up/Down/Home/End and click selection kept in the shell for
M2-004. The status bar reports the vault folder and note count; open/walk errors render
inline and never panic or exit. Files remain the source of truth: startup reads the
directory through `Vault::list_notes`, with no index or database. Follow-ups: M2-004
shows the selected note read-only, M2-003 adds palette actions including reload, and
selection auto-scroll into view can wait for a long-list task.
