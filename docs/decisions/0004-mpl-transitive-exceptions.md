# D-0004: Allow three MPL-2.0 GPUI transitive dependencies

- Status: accepted
- Date: 2026-11-25
- Task: M0-002, M0-004

## Context

The licence gate rejected six crates after `app-ui` added GPUI. `Zlib` covers two
permissive crates (`foldhash`, `slotmap`), and `libfuzzer-sys` (NCSA, permissive) appears
only because cargo-deny runs with all features. Three crates are MPL-2.0:

- `cbindgen` — build-time C bindings generator for the Apple-only GPUI backend.
- `dwrote` — DirectWrite font backend used by `zed-font-kit` on Windows.
- `option-ext` — a tiny `OsString` extension trait pulled by `dirs`/`zed-font-kit` on
  every desktop platform.

MPL-2.0 is file-level copyleft, not viral; none of these are modified, and there is no
permissive replacement inside the pinned GPUI route. The stack bans GPL/AGPL/EUPL but
requires permissive licences, so this needs an explicit exception.

The user approved per-crate exceptions on 2026-11-25.

## Decision

Allow MPL-2.0 only for the exact versions above via `[[licenses.exceptions]]` in
`deny.toml`, and allow Zlib globally as a permissive licence. `NCSA` is allowed only for
`libfuzzer-sys`, which is a fuzzing-only artifact of the all-features check. Every other
crate remains on the permissive allow-list; GPL/AGPL/EUPL stay banned.

## Consequences

The gate is green and the exceptions are visible and version-pinned. Re-check at every
GPUI upgrade: if `option-ext` becomes avoidable upstream, remove its exception. MPL
obligations apply to those crates' own files only; we do not modify or vendor them.
