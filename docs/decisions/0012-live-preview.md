# D-0012: Live-preview editing path

- Status: accepted
- Date: 2026-11-25
- Task: M2-006

## Context

The stack proposed spiking `zorite-editor 0.11.7` for Obsidian-style live preview while
keeping the `gpui-kit =0.11.0` / `gpui-pre 0.3.14` pins. The spike
([S2](../archive/spikes/live-preview.md)) tested that candidate, the `gpui-base::text::editor_host`
seam and the existing `TextView` path.

Findings:

- `zorite-editor 0.11.7` does not compile against `gpui-pre 0.3.14`: it and `gpui-bidi`
  still contain explicit `IntoElement` impls that conflict with the blanket impl added
  in the pinned snapshot. All published `gpui-bidi` versions fail the same way. A local
  patch proved the feature set is real, but adopting it would mean forking two
  single-maintainer crates.
- With that patch, live preview, marker reveal, undo and the save/dirty contract all
  worked, but the editor auto-grows and re-lays out the whole note per edit: ~0.77 s per
  keystroke at 107 KB and ~11 s at 401 KB. That fails the product's note-size target.
- `gpui-base::text::editor_host` is a Markdown render + geometry seam for an external
  editor; it is not an editing engine and inherits the same scroll/large-file work.
- The `TextView` reading view already shipped in M2-004 handles Markdown in the
  stack with no new dependencies.

## Decision

Reject `zorite-editor` for now; do not add a dependency or fork. v0.1 gets preview as a
second view over the existing editor buffer:

- M2-007 keeps the M2-005 raw `Textarea` editor unchanged and adds a raw/preview toggle
  (`f5`, free in both the shell and the input context) with a visible mode indicator.
- Preview renders the live buffer with `gpui_component::text::TextView::markdown`, i.e.
  exactly the bytes `ctrl-s` writes. Dirty state, save, external-change refusal and the
  switch rule keep working in both modes.
- No new crate, no pin change. `TextView` scroll resets on toggle; M2-007 records that
  as the predictable behaviour.

Revisit live-preview editing only when all of these hold: `zorite-editor` (or a
successor) builds against the then-current `gpui-pre` without a fork, per-keystroke cost
is acceptable at ~100 KB notes, and the host can provide scroll-into-view. A future
`editor_host`-based WYSIWYG surface is a separate, larger task with its own ADR.

## Update

- 2026-12-08: D-0035 is proposed to re-spike `zorite-editor 0.11.13` against
  `gpui-kit 0.13.0` / `gpui-pre 0.3.16` / Rust 1.100. Nothing is adopted until M9-001
  passes; the fallback in this decision remains the default.

## Consequences

v0.1 ships a read/preview toggle rather than WYSIWYG editing. The escape hatch is clear:
the raw editor stays the source of truth, so a later WYSIWYG editor can replace the
surface without touching storage, save or the M2-005 conflict rules. The known cost is
that preview and editing are separate modes; the known win is that no single-maintainer
fork or large-file regression enters the stack before v0.1.
