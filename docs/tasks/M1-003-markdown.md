---
id: M1-003
title: Markdown and frontmatter parsing
phase: M1
status: doing
depends_on: [M1-002]
branch: task/M1-003-markdown
---

## Goal

Turn a note's bytes into frontmatter data plus indexed Markdown facts (headings, links,
wikilinks, tags, code fences) with byte offsets that remain valid for the original text.
Parsing is read-only and never rewrites a note.

## Context

- Stack §4 (frontmatter split; pulldown-cmark options; no YAML metadata option),
  §14 risk 8 (YAML fidelity).
- Parse frontmatter ourselves; do not enable pulldown-cmark's metadata option.

## Scope

In:

- Frontmatter split: leading `---` block with byte ranges, typed struct plus a generic
  unknown-key map (`serde-saphyr`), tolerant failure (leave the note unmodified).
- Markdown facts via pulldown-cmark with an explicit options allow-list: headings,
  links, images, inline code, fenced code language, block quotes, lists.
- Wikilinks `[[note]]`/`[[note|alias]]` and tags `#tag` with byte offsets; Obsidian
  callouts recognized as block quotes with a type.
- Fixture corpus (Obsidian-style) plus proptest: no panic, offsets are char boundaries
  and within the source, deterministic output.
- A decision record for `pulldown-cmark`/`serde-saphyr` pins and their options.

Out:

- Task metadata parsing (M3), rendered Markdown, editing, frontmatter line patching.
- YAML re-serialization; comments are preserved only by not touching the file.

## Acceptance criteria

- [ ] Frontmatter splits correctly with and without a closing fence, CRLF and BOM.
- [ ] Typed fields parse; unknown keys are retained in the generic map; invalid YAML
      returns an error without modifying anything.
- [ ] Headings/links/wikilinks/tags report byte offsets that slice the original text.
- [ ] Code fences do not produce false tags or wikilinks.
- [ ] Proptest and fixtures pass; parsing a 1 MB note is not pathological (record time).
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core markdown
nix develop -c cargo test -p app-core frontmatter
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.

## Result
