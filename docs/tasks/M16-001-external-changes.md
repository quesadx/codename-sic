---
id: M16-001
title: Pick up notes created outside the app
phase: M16
status: doing
depends_on: []
branch: task/M16-001-external-changes
---

## Goal

A note or folder created or edited outside ksic (git pull, a sync tool, another editor)
appears in the tree, quick switcher and Tasks without restarting the app.

## Context

Found in the M15-011 gate walkthrough: `app-ui` has no file watcher (a comment in
`shell/panes.rs` defers it to `app-runtime`'s watcher), so a folder added to a running
vault is invisible until restart.

## Scope

In: wire the `app-runtime` watcher into the shell's reload path. Out: remote sync.

## Acceptance criteria

- [ ] A file created outside the app shows in the tree and quick switcher within a second.
- [ ] A dirty buffer is never overwritten by a reload.

## Log

- 2026-12-12 agent: filed from the M15-011 walkthrough.
