---
id: M15-002
title: .ksic storage and the inbox setting
phase: M15
status: todo
depends_on: [M15-001]
branch:
---

## Goal

Settings and keymap live in `<vault>/.ksic/`, the capture inbox is a setting, and the
disposable/durable split is explicit. D-0048 must be accepted before this starts.

## Context

- D-0048 sets the storage rules, the read-through fallback and the `inbox` setting.
- Both hardcoded `"Inbox.md"` sites (`shell/mod.rs:109`, `shell/rows.rs:187`) read the
  setting after this task.
- Per-folder `Inbox.md` creation stops in M15-005 (capture routing); this task only
  introduces the setting.

## Scope

In: `app-runtime` settings/keymap loading, `.ksic/.gitignore`, the `inbox` setting, the
two call sites, palette **Open inbox**, tests.

Out: capture routing, `projects.json`, per-vault UI for editing settings, deleting or
moving any old config file.

## Acceptance criteria

- [ ] `settings.json` and `keymap.json` are read from `.ksic/`; a vault without them falls
      back to the old config-directory file; old files are never deleted or moved.
- [ ] An unreadable or unparsable file keeps defaults, shows a visible warning and is
      never overwritten.
- [ ] Writes are atomic (temp file, sync, rename).
- [ ] `.ksic/.gitignore` is written containing `workspace.json` and nothing else is
      added to it.
- [ ] `inbox` (vault-relative, default `Inbox.md`) replaces both hardcoded sites; a task
      row hides its source note only for that file.
- [ ] Palette **Open inbox** opens (and creates on first use) the configured note.
- [ ] Tests: fallback, unreadable file keeps defaults, atomic write, `inbox` default and
      override.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-runtime -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
