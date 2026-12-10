# Proposal: replace syntect with a Markdown span highlighter

Status: proposed, not scheduled. This is a design brief for a follow-up agent, not a
task or a decision record. Implementing it needs a task file and an ADR (it changes the
highlighting stack chosen in M8-007 and listed in `stack_revision_2.md`).

Reference: `assets/zed-editor-reference.png` shows Zed's syntax highlighting over this
repository.

## Problem

The note editor enables `gpui-kit`'s `syntect` feature
(`app-ui/Cargo.toml`, `shell/mod.rs` `.language("markdown")`). That engine:

- loads bat's full TextMate grammar set (~200 languages) to highlight one language;
- is line-regex based with embedded grammars, and reparses the whole note on every
  keystroke up to 64 KiB (`syntect_backend.rs`); larger notes get a 150 ms debounce;
- maps Markdown scopes lossily: headings land on `title` (gold), while link text,
  quotes, list markers and most inline markers fall through unstyled.

Synthetic release benchmarks with the pinned crates (syntect 5.3 + two-face 0.4.5 with
`regex-fancy`, vs pulldown-cmark 0.13), this host:

| Note | syntect | pulldown-cmark |
|---|---|---|
| 64 KiB prose | ~298 ms/parse | ~1.4 ms |
| 1 KiB with one 40-line Rust fence | ~175 ms/parse | ~0.002 ms |
| 64 KiB mostly Rust fences | ~10.7 s/parse | ~0.4 ms |

The fence case is the killer: typing inside or after a code block stalls input. These
numbers are synthetic and must be reproduced in-app before the task is accepted.

## Core concept

Build a **span producer, not a syntax engine**. One pass over the text with
`pulldown-cmark` (already a dependency of `app-core`) emits flat, non-overlapping byte
ranges tagged with a semantic kind. The host maps kinds to its own theme; the core knows
nothing about colors, GPUI, Rope, or the vault.

This is the smallest thing that fixes both problems: correct coverage and linear speed,
with no grammar loader, no regex compiler, no injections, no new dependency.

## Proposed API

Start as `app_core::markdown::spans` next to the existing `MarkdownFacts` parser; do not
create a crate yet. The API is deliberately host-agnostic so it can be extracted later.

```rust
pub struct Span {
    pub range: Range<usize>, // byte offsets into the input
    pub kind: Kind,
}

#[non_exhaustive]
pub enum Kind {
    Heading { level: u8 },
    Strong,
    Emphasis,
    CodeSpan,
    CodeBlock { language: Option<Range<usize>> },
    LinkText,
    LinkDestination,
    LinkMarker,
    Quote,
    ListMarker,
    TaskMarker { checked: bool },
    Wikilink,
    Tag,
    ThematicBreak,
}

/// Flat, ordered, non-overlapping; every range is a valid char boundary.
pub fn spans(text: &str) -> Vec<Span>;
```

Rules:

- Byte ranges, documented as such. No strings copied out of the input.
- Spans may be empty only for structural events; drop empties.
- Overlaps are resolved inside the core with a fixed precedence (code block > code
  span > link destination > link text > wikilink > tag > heading > strong > emphasis >
  quote > list marker). Document and test the order.
- Skip Markdown inside fenced code; the fence content is one `CodeBlock` span.
- Reuse the `OPTIONS` allow-list (`ENABLE_GFM | ENABLE_TASKLISTS`) so the editor, the
  index and the preview agree on what Markdown is.
- No options struct, no incremental state, no language registry until a second consumer
  exists. Premature generality is the failure mode this proposal avoids.

## Integration

- `app-ui` implements `gpui_kit::base::input::InputHighlighter` and installs it with the
  public `EditorState::set_highlighter_factory`; the kit's `ensure_highlighter_factory`
  does not overwrite an application factory. Keep the existing factory for non-Markdown
  languages returning `None`.
- `update(edit, text, …)` parses and stores the spans; `styles(range, resolver)` binary
  searches the visible range and maps `Kind` to the theme's existing names (`title`,
  `emphasis.strong`, `text.literal`, `link_uri`, …); `fold_ranges` returns empty because
  folding is off.
- Keep the current size policy: synchronous parse at ≤64 KiB, debounced background parse
  above it, old spans kept meanwhile. pulldown-cmark makes the synchronous path cheap.
- Remove the `syntect` feature from `app-ui/Cargo.toml` in the same change, and measure
  startup time and binary size before/after.

## Correctness cases to pin

- ATX and setext headings; `#` markers vs heading text.
- Strong/emphasis nesting, escapes, inline code with backticks and embedded backticks.
- Fenced/tilde/indented code; language token; Markdown-looking text inside fences.
- Links and images with titles; reference links; autolinks; bare URLs (GFM).
- Quotes, callouts, lists, ordered lists, task markers.
- Wikilinks and tags outside code, HTML and link ranges (reuse the app-core scanner).
- CRLF, unicode, and byte ranges on char boundaries.
- Frontmatter: decide whether the editor shows it; if it does, dim it as one span.
- Property test: spans are ordered, non-overlapping, in bounds, split on char boundaries.
- Snapshot tests for a representative note; a divan bench for 1 KiB and 64 KiB inputs.

## Scalability and publication path

Do not publish yet. The portable core is `&str -> Vec<Span>` with a `Copy` kind enum, no
app or GPUI types; that is already crate-shaped. Extract it to a `markdown-*` workspace
crate and publish only when either:

1. a second consumer inside sic needs it (live preview, export, CLI), or
2. the API has survived app parity and a stable release cycle.

When extracted: MIT OR Apache-2.0, workspace MSRV, no default features, docs with an
example, the bench and proptest included, `publish = false` until the name and API are
settled. If a second language ever needs highlighting, add language adapters around the
same span contract; do not turn the Markdown parser into a generic engine.

## Explicit non-goals

- A general-purpose syntax engine or grammar DSL.
- Embedded per-language highlighting inside fences (see trade-off).
- Incremental parsing in v1; add a line/block cache only if the bench budget is missed.
- Live preview or WYSIWYG; the span core may feed it later, but that is a separate task.

## Trade-off to decide

Dropping syntect loses language coloring inside fenced code. Given that path costs
~175 ms per 40-line Rust block per keystroke, uniform `text.literal` styling is a
reasonable v1. If fence coloring is required, keep it as an optional, separately
debounced adapter for a small language allow-list — not as a reason to keep syntect.

## Fallback

If only the missing colors matter, a ~20-line scope/theme mapping change in the current
syntect path is cheaper than this proposal. This plan is justified by input latency,
startup cost and dependency size, not by the color bug alone.

## Open questions for the next agent

1. Reproduce the benchmark in-app; is ordinary typing actually affected, or only code
   fences?
2. Is fence-language coloring a v1 requirement?
3. Does the editor buffer include frontmatter?
4. Reconcile M8-007's syntect choice with `stack_revision_2.md`, which names
   tree-sitter: the ADR must say why a purpose-built span parser beats both.
5. Does the M9-001 live-preview spike create a second consumer of `spans`?
