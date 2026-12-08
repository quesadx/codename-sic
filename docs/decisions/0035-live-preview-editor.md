# D-0035: Live Preview editor path

- Status: proposed
- Date: 2026-12-08
- Tasks: M9-001, M9-002, M9-003, M9-004

## Context

D-0012 rejected `zorite-editor 0.11.7` for the first editor because it did not compile
against the pinned GPUI snapshot and a patched build cost about 0.77 s per keystroke at
107 KB. That decision deliberately kept the raw `TextareaState` editor and a read-only
`TextView` preview.

The product now asks for true Obsidian-style Live Preview: rendered Markdown while
typing, with the construct under the caret revealing its source. That is an editing
surface, not a second reading pane; the current editor cannot be styled into it because
`HighlightStyle` cannot hide markers or change heading line heights.

The blocker has changed. `zorite-editor 0.11.13` (2026-12-08) requires `gpui-pre ^0.3.16`.
`gpui-kit 0.13.0` pins `gpui-pre =0.3.16`, but requires Rust 1.100; sic is pinned to Rust
1.99.1, `gpui-kit 0.11.0` and `gpui-pre 0.3.14`. Zorite is MIT; its normal dependencies
are `gpui-bidi 0.1.3` (MIT) and `zorite-markdown 0.10.3` (MIT). It auto-grows and leaves
the scroll container to the host. Its 0.11.13 source has a shaping window and windowed
paint, so the old large-file result must be re-measured rather than assumed.

Tabs (M8) are independent and do not require this decision. The user approved planning
this migration; no pin changes may land until the spike proves them.

## Decision (proposed)

Adopt `zorite-editor =0.11.13` as the note editing surface, with
`gpui-kit =0.13.0` / `gpui-pre 0.3.16` and Rust 1.100, **only if M9-001 passes all
gates**:

- the whole app compiles and `./scripts/check.sh` passes with no forked or patched crate;
- 100 KB notes type at p95 under 50 ms, and 400 KB remains usable;
- reveal-on-caret, caret scroll-into-view, undo/redo, selection, paste and save/conflict
  work in a real UI session;
- IME and accesskit exposure are at least as good as the current editor, or Source mode
  is a documented accessible fallback;
- licences and the dependency policy stay clean, with one `gpui-pre` version and no
  `openssl-sys`/`aws-lc-sys`.

If the spike fails, D-0012 stays unchanged, the pins stay at Rust 1.99.1 / `gpui-kit
0.11.0`, and the read-only preview remains the fallback. M9-002..004 remain blocked.

If it passes:

- M9-002 lands the Rust 1.100 + `gpui-kit 0.13.0` upgrade as its own green,
  behaviour-preserving task.
- M9-003 replaces the per-tab note `TextareaState` with zorite `EditorState`. Live is the
  default editing mode; `clear_markdown_style` on the same buffer gives Source mode; the
  existing `TextView` remains the reading view behind `f5`.
- M9-004 routes links, hardens large-file scrolling, checks keybindings, IME, undo and
  accessibility, and records the evidence.
- Save, dirty, external-change conflict, atomic write and quit/close safety keep the
  existing contract. The editor is a surface over the same buffer, not a new storage
  path.

No custom WYSIWYG engine is planned. That would be a much larger, higher-risk project
with its own ADR.

## Consequences

The app takes a platform upgrade (Rust 1.100, `gpui-kit 0.13.0`, Nix/CI) before it can
offer true Live Preview. That upgrade touches the whole UI and may surface API or
accessibility regressions even if zorite itself works. Zorite is a single-maintainer
dependency; it stays behind the editor surface so a future swap does not touch storage
or save rules. Its auto-growing layout makes the host responsible for scroll and caret
reveal, and large notes remain the main performance risk.

The M8 tab model is unaffected: it holds whichever editor entity the tab uses. If the
spike is a no-go, tabs still ship and the reading preview remains the editor's second
mode.
