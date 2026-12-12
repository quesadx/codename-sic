---
id: M8-030
title: One size scale, no bold chrome, hyphen separators
phase: M8
status: done
depends_on: [M8-029]
branch: task/M8-030-size-scale
---

## Goal

Every dimension the UI draws comes from one table, chrome hierarchy comes from colour
and size instead of weight, and every user-facing separator is a plain hyphen.

## Context

- Surfaces had grown one-off sizes (26px rows, 34px bars, 31.5px group headers, 235px
  fields, 6px dots, 38px toast offsets), so bars and rows did not line up and zoom did
  not scale evenly.
- Section labels used bold to read as headings, which made chrome compete with row
  titles; the same role is carried by the 12px muted size.
- Strings mixed `·` separators with other punctuation across panes, notices, aria
  labels and tests.

## Scope

In: new `app-ui/src/scale.rs`, every `app-ui` UI file that drew a size
(`top_bar`, `tabs`, `sidebar`, `tree`, `rows`, `format`, `status_bar`, `render`,
`palette`, `dialogs`, `content`, `calendar`, `projects`, `garden`, `editor`,
`onboarding`, `theme`, `calendar_view`, `lib`, `shell/tests.rs`), `docs/DESIGN.md`, this
task file.

Out: Markdown heading weight and `**bold**` content emphasis (content, not chrome), the
historical task files' `·` strings, `docs/PRODUCT.md`'s `Platform` value.

## Acceptance criteria

- [x] `scale.rs` holds the 4px rhythm, `ROW` 24px, `BAR` 32px, icon, mark, hairline and
      panel measures; a unit test guards the rhythm.
- [x] Every UI surface draws its sizes from it; no one-off row, bar, field, dot or
      toast size remains.
- [x] No bold in UI chrome; section and page headings lead by colour and the 12px role.
- [x] User-facing strings and aria labels use ` - `, and tests expect the same.
- [x] `nix develop -c cargo test -p app-ui` and `./scripts/check.sh` pass.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M8-030-size-scale`. Added `scale.rs` (4px rhythm,
  ROW/BAR, icons, marks, hairlines, panel measures, window bounds, mono and scroll
  constants) and swept every UI file onto it; removed the old one-off sizes. Dropped
  `FontWeight` from chrome and moved section/page headings to colour and the 12px role.
  Replaced `·` with ` - ` in strings, aria labels and tests. Updated `DESIGN.md` with the
  size scale.
- 2026-12-11 agent: `cargo test -p app-ui` 290 passed and `./scripts/check.sh` green.
