# D-0042: Rename and move rewrite note links

- Status: accepted
- Date: 2026-12-10
- Task: M13-001
- Amends: D-0040

## Context

A note link is text: `[[Target]]` or `[text](relative/Target.md)`. The index resolves
that text to a path for backlinks, but renaming or moving the target left the text
pointing at a path that no longer exists. D-0040 recorded that limit for note links and
kept calendar event links stale by design.

## Decision

- Renaming or moving a note or folder rewrites every `[[wikilink]]` and local Markdown
  link in the vault that resolved to a moved path. Aliases, `#heading`, `^block`,
  embeds, `.md` style and root-absolute destinations are preserved.
- The rewrite runs from the vault's note bytes, never from the SQLite index: files stay
  the source of truth and a stale or missing database cannot leave links behind.
- An affected note with unsaved changes refuses the rename or move before any write, so
  its buffer can never save the old target over the rewrite.
- Bare `[[Stem]]` links stay bare while the stem still resolves to the moved note; when a
  collision would redirect them, the full new path is written instead.
- A moved note's relative Markdown links are re-based on its new folder even when their
  target did not move.
- Event `X-SIC-LINK` paths are not rewritten; D-0040 still governs them.

## Consequences

A rename or move costs one read and parse pass over the vault on the UI thread; the
shortcut comment in `app-ui/src/shell/tree.rs` names the upgrade path. Links the parser
cannot locate byte-for-byte (reference-style definitions, escaped or angle-bracket
destinations) stay stale rather than being guessed at. Index rows follow the next normal
rescan. No link table, path map or new metadata syntax is added.
