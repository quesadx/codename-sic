---
id: M8-015
title: Preview memory guard and clean-tab rope sharing
phase: M8
status: done
depends_on: [M8-014]
branch: task/M8-015-preview-memory
---

## Goal

Land the measured memory work from performance Run 4 without changing how normal notes
behave: bound the reading preview's retained memory, stop keeping a second copy of a
clean tab's text, and keep the small tab-dot and top-bar polish that came with it.

## Context

The pinned `TextView` keeps roughly 45 KB of state per rendered block. A 1.06 MB note
made of 38,000 list items reached 1.76 GB `RssAnon` in preview, and a 280 KB /
10,000-item note reached 493 MB. Separately, every clean tab kept the note as a
`String` beside the editor's rope. Both were measured in Run 4 of `PERFORMANCE.md`
(PERF-008, PERF-009) on this host; the numbers are single-host, not medians, and were
taken in release under X11.

## Scope

In: `app-ui/src/shell/editor.rs`, `app-ui/src/shell/format.rs`,
`app-ui/src/shell/mod.rs`, `app-ui/src/shell/tabs.rs`,
`app-ui/src/shell/top_bar.rs`, `app-ui/src/shell/tests.rs`, `app-ui/Cargo.toml`,
`Cargo.lock`, `PERFORMANCE.md`, this task file.

Out: replacing the syntax highlighter (`docs/archive/spikes/markdown-highlighter.md` is a proposal, not
scheduled), virtualized preview, preview features, any visual redesign.

## Acceptance criteria

- [x] Switching a note over 1,000 non-empty lines into preview keeps the raw editor and
      shows `Preview is limited to 1,000 lines (this note has N); edit it raw.`
- [x] A preview tab that reloads into an oversized note returns to raw with the same
      notice; a 1,000-line note still previews.
- [x] A clean loaded tab stores the saved text as the editor's rope (shared chunks), not
      a second `String`; save, reload, overwrite and external-write paths refresh it.
- [x] The tab dirty dot sits beside the title and the top-bar jump control keeps its
      bordered hover treatment.
- [x] `nix develop -c cargo test -p app-ui` passes (154 lib tests).
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: the working tree carried completed Run 4 work plus the user's tab
  and top-bar polish. This branch only lands it: no code changed during the commit.
- 2026-12-09 agent: `nix develop -c ./scripts/check.sh` green on the tree before the
  commit (11 allowed unmaintained-warning advisories, unchanged).
- 2026-12-09 agent: measured on this host (release, X11): preview of the 10,000-item
  note 493.1 MB → 43.8 MB `RssAnon`, the 38,000-item note 1,764.6 MB → 53.3 MB, one
  5 MB note tab 162.8 MB → 156.4 MB, idle small vault unchanged at 45.3 MB.

## Result

Landed the preview line guard (`PREVIEW_MAX_LINES = 1_000`, checked on toggle and on
reload, with the inline notice), the clean-tab rope sharing (`NoteBody::Loaded` holds
the saved `Rope` and the content hash, refreshed on save, reload, overwrite and external
writes), and the accompanying tab-dot and top-bar jump polish. Both fixes are recorded
as PERF-008 and PERF-009 in `PERFORMANCE.md`; the measurements above are single-host.
`blake3` becomes a direct `app-ui` dependency because the loaded tab stores the
`blake3::Hash` returned by `app-core`'s vault API.
