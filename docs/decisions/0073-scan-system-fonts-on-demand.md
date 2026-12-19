# D-0073: Scan the system fonts on demand, not at start

- Status: accepted (approved by the user, 2026-12-19)
- Date: 2026-12-19
- Task: M61-001

## Context

`CosmicTextSystem::new` in `gpui-pre-wgpu` calls cosmic-text's `FontSystem::new()`, which
scans every font directory in the fontconfig set on the main thread before the window
exists: 614 faces on the NixOS test host, 20 ms of the 59 ms launch to first frame
(probe in `docs/PERFORMANCE.md`, Run 24). ksic's own text never needs them: the UI font is
the bundled IBM Plex Sans (`app-ui/src/theme.rs`, one family everywhere). System fonts are
only a fallback for glyphs Plex does not have (CJK, emoji, symbols).

## Decision

Patch `vendor/gpui-pre-wgpu` so `CosmicTextSystem::new` starts with an empty database. The
machine's fonts are scanned once, at the first of:

- a line that shapes a printable glyph no loaded font covers (`glyph_id == 0`): the scan
  runs, then the line is shaped again;
- `all_font_names()` (the kit never calls it on the desktop);
- `KSIC_SYSTEM_FONTS=1` in the environment (the upstream behaviour, for a bisect or a
  packager that wants it).

The scan builds upstream's own `FontSystem::new()` and appends its faces after the bundled
ones, which keep their ids; the `FontSystem` is then rebuilt with the same locale and
default families, so afterwards the text system is what upstream builds. The delta is in
`vendor/gpui-pre-wgpu/PATCH.md`.

## Consequences

- Measured on this host, same build, `scripts/perf.sh 5`, release without LTO: launch to
  first frame 62 -> 39 ms (-37%), idle `RssAnon` 10.0 -> 9.5 MB, `RssFile` 83.6 -> 77.6 MB,
  CPU in the first 6 s 90 -> 50 ms. The fat-LTO numbers are in Run 24.
- A note with a character outside Plex (CJK, emoji, arrows) pays the 20 ms scan once, on the
  frame that first shows it, on the UI thread. Checked live with Japanese and emoji note
  names: they render, and the log shows one scan.
- A family that exists only on the system and is named explicitly no longer resolves before
  the scan. ksic names none (settings and themes carry no font family); the kit's
  monospace probe at start now finds no installed alternate and ksic's theme then sets the
  bundled family, which is what it did before.
- `monospace_font_ids` (cosmic-text's monospace fallback list) is rebuilt by the scan, so
  it is complete afterwards, as before.
- A `gpui-kit` bump re-applies `PATCH.md`; drop the vendor patch when upstream makes the
  scan lazy.
- Rejected, measured as the upper bound: leaving the scan eager costs the 20 ms. A
  background-thread scan was not built: the kit resolves a family before any window, so the
  main thread would wait for it, and a merge at an unknown moment would change layouts
  already cached.
