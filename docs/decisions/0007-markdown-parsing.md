# D-0007: Markdown and frontmatter parsing

- Status: accepted
- Date: 2026-11-25
- Task: M1-003

## Context

`app-core` must index Markdown without rewriting notes. The stack names
`pulldown-cmark` for events with byte offsets, and `serde-saphyr` for frontmatter YAML
because `serde_yaml` is archived. YAML fidelity is risk 8: comments, key order and
formatting must survive; the mitigation is to patch lines later instead of
re-serializing.

## Decision

Add these to `app-core`:

- `pulldown-cmark` `0.13` (resolved `0.13.6`) with the option allow-list
  `ENABLE_GFM` only. No YAML metadata option, no math, no built-in wikilinks, no
  heading attributes. Frontmatter is split before the parser sees the body.
- `serde-saphyr` `2.2` with `default-features = false, features = ["deserialize"]`
  (resolved `2.2.0`); `serde` 1 with `derive` and `serde_json` 1 for the unknown-key
  value map.
- `proptest` 1 for tests only.

Parsing is split into three layers:

1. `frontmatter::split` finds a leading `---` block and reports the block and YAML
   byte ranges. A BOM is skipped, CRLF is accepted, and an unclosed fence leaves the
   whole note as body. `frontmatter::parse` deserializes `title`, `tags`, `aliases`
   (scalar or list), `created` and `updated` into a typed struct and keeps every other
   key in `extra` as `serde_json::Value`. Invalid YAML is an error; nothing is written.
2. `markdown::parse` collects headings, links, images, code spans, fenced code
   languages, block quotes, lists, wikilinks and tags from pulldown-cmark events with
   byte offsets. Code spans, code blocks, HTML and link/image ranges are excluded from
   the raw wikilink/tag scan, so fences cannot produce false facts. Callouts are
   recognized from the first quoted line, including Obsidian types beyond GFM.
3. `note::parse` combines both and shifts body offsets to full-note offsets.

## Consequences

Frontmatter stays byte-identical because nothing serializes it back. Unknown keys
remain available for projects and later features. Ranges from pulldown-cmark may
include a trailing line ending for block elements; callers treat them as source spans,
not exact display text.

Obsidian syntax is scanned rather than semantically parsed: wikilink targets keep
`#heading`/`^block` text unresolved, trailing slashes are dropped from tags, and
callout types are lowercased strings. Upgrade when backlinks or embed resolution need
structured targets. Revisit the `pulldown-cmark` pin when upstream releases a newer
minor; the option allow-list must stay explicit.
