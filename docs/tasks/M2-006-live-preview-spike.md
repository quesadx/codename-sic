---
id: M2-006
title: Live-preview editor spike
phase: M2
status: done
depends_on: [M2-005]
branch: "task/M2-006-live-preview-spike"
---

## Goal

Decide how sic gets Obsidian-style live preview on top of the M2 editor. Build the
candidate, measure it against the alternatives, and leave an accepted decision plus a
concrete integration scope. No production behaviour change is required if every candidate
fails.

## Context

- Stack §4 (live-preview candidates), §14 risk 9, and the candidate table.
- Candidates: `zorite-editor` `0.11.7` (MIT, built on `gpui-pre ^0.3.12`) versus custom
  work on `gpui-kit`'s editor/`TextView`. `gpui-component`'s editor stays the raw mode.
- The spike must not disturb the exact `gpui-kit` pin or the save contract from M2-005.

## Scope

In:

- Build `zorite-editor` against `gpui-kit =0.11.0` in a scratch crate or a branch-local
  optional feature; do not merge a dependency that fails the licence gate or needs a
  `gpui-kit` change.
- Evaluate: compile time, resolved versions/duplicates, licence, API fit with load/save
  and dirty state, marker hiding/reveal on caret, wiki-links/tags/tables, IME/undo,
  scrolling and a large file (roughly 100 KB+).
- Compare with the smallest custom path: `TextView`-based preview that updates from the
  editor, and `gpui-kit`'s editor host if present.
- `docs/archive/spikes/live-preview.md` with evidence and a go/no-go; accepted ADR naming the
  path and, if adopted, the exact pin.
- If the recommendation is no-go, name the smallest fallback that still gives v0.1 a
  preview, and keep the existing raw editor untouched.

Out:

- Shipping the preview (M2-007), maths/Mermaid rendering, plugin extension hooks.
- Changing `gpui-kit` or other stack pins.

## Acceptance criteria

- [x] The candidate builds or its failure is recorded with the exact error and version.
- [x] Licence, transitive dependencies and duplicate-crate impact are recorded.
- [x] Real editing/save/dirty behaviour and large-file behaviour are observed, not assumed.
- [x] ADR is accepted with a go/no-go and M2-007's scope.
- [x] `./scripts/check.sh` stays green; the workspace pin set is unchanged unless adopted.
- [x] Follow-ups are task files or explicit out-of-scope notes.

## Verification

```
nix develop -c ./scripts/check.sh
nix develop -c cargo tree -d
```

Record the spike commands and observations in `docs/archive/spikes/live-preview.md`, and link it
from the log.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.
- 2026-11-25 agent: branch `task/M2-006-live-preview-spike`; started.
- 2026-11-25 agent: scratch crate `/tmp/sic-spike/live-preview` with
  `gpui-kit =0.11.0`, `gpui-pre =0.3.14`, `zorite-editor =0.11.7`, `app-core` (path).
  `cargo build` fails: `gpui-bidi 0.1.2` (and 0.1.1/0.1.0) hit
  `E0119: conflicting implementations of trait IntoElement for type RtlText` against
  `gpui-pre 0.3.14`'s blanket `impl<T: Element> IntoElement`. A local throwaway patch
  (delete the redundant impl in `gpui-bidi` and the identical one for `EditorElement`
  in `zorite-editor` 0.11.7) builds and runs; the published crates target
  `gpui-pre 0.3.12` (zorite's own lock). Full evidence and code: S2
  [docs/archive/spikes/live-preview.md](../archive/spikes/live-preview.md).
- 2026-11-25 agent: with the patch, live preview rendered headings, emphasis, inline
  code, links/wiki-links/tags, task checkboxes, a table, a blockquote and a rust code
  fence; markers revealed on the caret line and hid when the caret moved away; undo
  fired `Changed`; `ctrl-s` wrote 14182 bytes through `Vault::write_note` and cleared
  dirty. IME was not exercised (no IME on this host). The editor auto-grows: the outer
  scroll container did not follow `ctrl+End`, so the host must implement scroll-into-view.
- 2026-11-25 agent: large-file measurement (real X11 key input, `Changed` timestamps):
  106,877 bytes → ~0.77 s per keystroke; 401,302 bytes → ~11 s per keystroke. Unusable
  at the product's size target, so the candidate is a no-go even if the build issue is
  fixed.
- 2026-11-25 agent: dependency/licence check on the scratch graph: new packages are
  `zorite-editor` (MIT), `zorite-markdown` (MIT), `gpui-bidi` (MIT), `sha2 0.11.2`
  (MIT OR Apache-2.0); `cargo tree -d` adds no new duplicate crate names. All on the
  allow-list. `gpui-base 0.11.0`'s `text::editor_host` is present but is a render +
  geometry seam for a host-owned editor, not an editing engine.
- 2026-11-25 agent: decision recorded as accepted D-0012
  ([0012-live-preview.md](../decisions/0012-live-preview.md)): no `zorite-editor`, no
  fork; M2-007 uses the `TextView` preview fallback with an `f5` raw/preview toggle over
  the unchanged M2-005 editor buffer. The workspace Cargo.toml/Cargo.lock are untouched.

## Result

No-go for `zorite-editor 0.11.7` against `gpui-kit 0.11.0` / `gpui-pre 0.3.14`: the
published crate (and every published `gpui-bidi`) fails to compile on the pinned snapshot
with redundant `IntoElement` impls, and a patched local build showed live preview works
but costs ~0.77 s per keystroke at 107 KB and ~11 s at 401 KB. The accepted decision
(D-0012) keeps the M2-005 raw editor and gives M2-007 the `TextView`-from-buffer preview
toggle (`f5`), with no new dependency and no pin change. Evidence and reproduction:
[docs/archive/spikes/live-preview.md](../archive/spikes/live-preview.md). Follow-up: M2-007 implements
the fallback; re-spike zorite only when it supports the then-current `gpui-pre` and
large-file typing proves acceptable.
