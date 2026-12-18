# ksic — architecture

How the code is built today. Rules (what must never change without an ADR) are in
[AGENTS.md](../AGENTS.md); the reasoning behind each choice is in
[decisions/](decisions/README.md). The original stack survey, with its crate research
and risk list, is archived at [archive/stack_revision_2.md](archive/stack_revision_2.md);
where it disagrees with this file, this file and the code win.

## Shape

A Cargo workspace of seven crates. Files on disk are the truth; everything else is
derived or disposable. Only `app-ui` knows GPUI; the domain crates exchange plain
`&str`/`String`, paths and byte ranges, so a GPUI upgrade touches one crate.

```
app-ui ──► app-core, app-runtime, app-calendar, app-draw
app-cli ─► app-core, app-runtime, app-sync (keyring only)
app-web ─► app-ui (wasm only; the browser entry point)
app-runtime ─► app-core
app-core ─► app-draw (marker sniff only)
app-draw, app-calendar, app-sync: no workspace deps
```

| Crate | Owns | Key dependencies |
|---|---|---|
| `app-core` | Vault walk and atomic note I/O, trash, frontmatter, Markdown parse (headings, links, tags), SQLite + FTS5 index | `pulldown-cmark`, `serde-saphyr`, `rusqlite` (bundled; `sqlite-wasm-rs` on web), `ignore` (matcher only), `blake3`, `jiff` |
| `app-runtime` | Settings and keymap (JSONC), app paths, logging, file watcher that keeps the index current, `.ksic/workspace.json`, `.ksic/garden.json` | `serde_json_lenient`, `notify` 8 + debouncer, `tracing`, `dirs` |
| `app-calendar` | iCalendar model, vdir store, recurrence, ICS import/export (VTODOs in a file are preserved, not shown); CalDAV behind the `caldav` feature | `calcard` (the only place `chrono` appears), `jiff` |
| `app-draw` | Drawings: scene model, the SVG file with the scene embedded, spatial index, outline budget, hatch/arrow geometry, clipboard, hit-testing, editing state machine and undo (D-0059, D-0062). Pure Rust, no GPUI, no I/O | `serde_json`, `blake3` |
| `app-sync` | OS keyring secrets (always on); WebDAV/Google Drive sync and OAuth behind the `remote` feature | `keyring-core` + platform stores; `opendal-*`, `reqwest` (dormant) |
| `app-ui` | Window, shell, tabs, editors, views, palette, reminders; the `ksic` desktop binary | `gpui-kit`, `zorite-editor`, `hayro`, `nucleo-matcher`, `notify-rust` |
| `app-web` | `wasm-bindgen` entry point: `run(base_url)` calls `app_ui::web::run`; empty off wasm | `wasm-bindgen`, `console_error_panic_hook` |
| `app-cli` | `ksic` CLI for scripting: vault, search, secret commands | `clap` |

## On disk

```
<vault>/
  **/*.md                notes (UTF-8)
  **/*.svg               drawings ksic wrote (root `data-ksic="1"`); other SVGs are plain images
  other non-hidden files listed in the tree with a type icon; `.pdf` files open read-only in
  the PDF viewer, never indexed; other files stay listed but unopened
  Daily/YYYY-MM-DD.md    daily notes (setting `daily_folder`)
  Templates/             note templates ({{title}}, {{date}})
  calendar/*.ics         one event per file (vdir), optionally linked to a note; deleted events go to .trash/
  .trash/                deleted notes, folders and events
  .ksic/
    settings.json        optional per-vault settings (JSONC)
    keymap.json          optional per-vault keymap (JSONC)
    garden.json          where each Garden bed stands: folder -> [u, v] tile cell; durable, commits with the vault
    workspace.json       open tabs, split pane, folded folders — the only disposable file here
    .gitignore           written once, ignores workspace.json
  .obsidian/             preserved, ignored

$XDG_CONFIG_HOME/ksic/   settings.json and keymap.json fallback; `vault` lives here
                         ($KSIC_CONFIG_DIR overrides)
$XDG_DATA_HOME/ksic/     index-<vault hash>.sqlite3 — delete it any time
$XDG_STATE_HOME/ksic/    logs/, zoom, sidebar width, window size and place, welcome-seen
```

The note walk skips dot-directories and the root `calendar/`, so plumbing never shows
as notes. Other files it finds live in `VaultEntries::files` for the tree only; the
index, links and sync read `notes`.

## Main flows

- **Open a vault.** `app-runtime` loads settings and keymap (warnings, never a crash, on
  bad files), opens or rebuilds the index, and starts the watcher. `app-ui` restores the
  workspace tabs.
- **Read and save a note.** Reads run off the UI thread through
  `Shell::spawn_guarded` (`app-ui/src/shell/background.rs`): work in the background, apply
  only if a generation counter says the result is still current. Saves go through
  `app-core::vault`'s atomic write (temp file, sync, rename) and refuse when the file
  changed on disk since it was read (hash compare), offering reload or overwrite.
- **Index.** Every row is derived from note bytes. The watcher debounces events and calls
  `Index::sync_paths`, which re-reads and hashes before touching rows; anything unclear
  falls back to `Index::rescan`.
- **Calendar.** `app-calendar` keeps the parsed iCalendar and writes components back
  unchanged, so unknown properties, alarms and time zones survive edits. Recurrence is
  expanded for display only. Reminders fire from `app-ui` while the app runs. An event
  may carry one link to a note (`X-SIC-LINK`); the note's right panel lists its events.
  A note can point back with an `event:<uid>` Markdown link, inserted from the editor's
  right-click menu and opened in the Calendar on click (D-0065).
- **Rename and move.** Renaming or moving a note or folder rewrites links that point at
  it (D-0042) and event links that follow it (D-0052). Moving from the tree's drag and
  drop reuses the same background pass; entries land in a folder or the vault root.
- **PDF viewer.** A `.pdf` file tab (`Tab::File`) has a viewer in `app-ui/src/shell/pdf.rs`.
  Opening reads and parses the file off the UI thread with `hayro` once per document,
  keeping the parsed `Pdf` for the tab; only pages intersecting the viewport are
  requested, as individual background raster jobs (up to two at once per document,
  closest page first) so the first page paints without waiting for the rest. Page images
  are rasterised at 1.5× scale buckets (capped by page pixels/dimensions) and kept in a
  64 MB / 32-page LRU keyed by page and level; stale jobs for pages that scrolled away
  or an old zoom level are dropped, a page from a nearby level paints scaled while the
  exact level renders, and hiding a PDF tab releases its page rasters (the parsed
  document stays). Fit-width layout is virtualised to visible rows plus spacers;
  Ctrl/Cmd+wheel zooms around the pointer and `-`/`=`/`0` zoom from the keyboard
  (D-0068).
- **Split view and windows.** A tab dragged to the left or right side of the content
  area becomes the one split pane's tab; the tab stays in `Shell::tabs` so workspace
  saves, watcher refreshes and quit checks still see it, while the main strip skips it.
  The focused pane (`split_focused`) owns active-tab actions and the status bar. Drag
  moves compute the drop target and repaint only when it changes; layout changes once
  on drop. Workspace saves coalesce into one background atomic write, so a drop or tear
  never waits on fsync. Dropping a tab outside the window opens a new GPUI window with
  `Shell::new_with_tab`, reusing the source window's vault listing: a note moves as its
  live `NoteView` (editor entity, undo history, unsaved text) and is re-subscribed to
  the new shell; an open PDF moves with its parsed document and page cache; views and
  drawings rebuild from their saved entry after a drawing flush. Shells register in an
  app registry, so quit checks dirty tabs and events across every window and window close
  guards only its own; torn-off windows share the vault but only the original window
  writes `workspace.json`.

- **Math.** Zorite asks `app-ui/src/shell/math.rs` for each formula's raster: `ratex`
  parses and lays the LaTeX out as SVG with embedded KaTeX outlines, gpui's `resvg`
  rasterises it at 2×, and one cache keyed by source serves every editor and the form
  (cleared on a theme or zoom change). The math form (`math_form.rs`, gallery in
  `math_palette.rs`) writes plain `$$…$$` through the editor's `replace_range` (D-0060).
  Its visual editor is `math_tree.rs`: LaTeX parsed into rows of atoms and boxes (what it
  cannot model stays raw), a caret and Word-style edits, written back as LaTeX. The
  caret and empty boxes are drawn by typesetting decorated LaTeX; a click is mapped by a
  second layout in which atom `n` is coloured `#n`, read back from ratex's display list.

## Where things are in `app-ui`

`src/shell/` is the app: `mod.rs` (the `Shell` state), `layout.rs`/`render.rs` (frame),
`tabs.rs`, `strip.rs` (the strip's frame plan: slots that collapse, grow and fade on
the motion figure), `content.rs` and `split.rs` (tab model, pane layout, split/tab drag,
split exits and torn-off windows), `editor.rs` (zorite Live/Source
editors), `palette.rs` and `commands.rs` (palette and actions), one file per view
(`home.rs`, `calendar.rs`, `garden.rs`, `daylight.rs`: the Garden's time-of-day colour grade), `math.rs`,
`math_form.rs`, `math_palette.rs` and `math_tree.rs` (typeset formulas, the math form
and its visual editor), `tree.rs` and
`sidebar.rs` (the vault tree: a uniform virtual list of notes, drawings and other
files with drag-to-move, a shared context menu and edge autoscroll), `drawing.rs` (the drawing tab: canvas, input, autosave,
context panel, export popover), `drawing_tiles.rs` (cached 512 px raster tiles for heavy
boards), `pdf.rs` (the PDF viewer: lazy hayro rendering, bounded page cache, toolbar),
`welcome.rs` (the first-run welcome guide), `dialogs.rs` (every dialog), `themes.rs` (the
theme picker with live preview, switching and the Create a theme guide). `src/theme.rs` holds the design
tokens from [DESIGN.md](DESIGN.md); `src/theme/scheme.rs` is the GPUI-free scheme core
(the packed base16 set, base16 YAML in and out, and the contrast-guaranteeing palette
derivation) and `src/theme/user.rs` reads a user's theme folders. The 373 bundled
schemes are two read-only assets, `assets/themes/colors.bin` (33 fixed bytes each) and
`names.txt`, so a lookup is an offset: no parsing, no heap, and pages the kernel loads
only when a theme is touched. `settings.json`'s `theme` is `dark`, `light` or a scheme
id (`app-runtime`'s `Theme::Named`); the UI resolves it, user files first, and falls
back to dark for an id it cannot find. Shell tests live in `src/shell/tests/`, one file per
surface.

## The browser build

The same workspace runs in a browser tab (D-0058): `scripts/build-web.sh [--release]`
writes a static bundle to `target/web` (`index.html`, `pkg/ksic.js`, `pkg/ksic_bg.wasm`,
`assets/icons/`); serve it with any static server. `gpui-kit` renders to one `<canvas>`
through WebGPU, falling back to WebGL2. Stable Rust 1.100 builds it because the web
`gpui-kit` has default features off (its `web-threads` feature needs nightly).

- **Files.** `app_core::fs` is `std::fs` on desktop and an in-memory tree
  (`app-core/src/fs/mem.rs`) on wasm. Every crate that runs on web goes through it, and
  `scripts/check.sh` fails on `std::fs` there; `clippy.toml` bans the `Path` methods,
  `SystemTime::now`, `Instant::now` and `process::id` that compile but fail on wasm.
  The vault walk is ours (`Vault::walk`), not the `ignore` crate's, for the same reason.
- **Entry.** `app_ui::web::run` builds the web platform, seeds a sample vault at `/vault`
  and starts the same `startup` closure as the desktop. `app-web` only exports it.
- **Stand-ins.** Desktop-only pieces swap a stub module in through `#[cfg_attr(target_family
  = "wasm", path = ...)]`: the vault watcher, file logging and
  reminder pop-ups. The SQLite index lives in memory.
- **Not yet.** Nothing persists across a reload, and there is no remote vault until M34-005.

## Pins, patches and dormant code

- Exact pins: `gpui-kit =0.13.0` (pins `gpui-pre 0.3.16`; needs Rust 1.100),
  `zorite-editor =0.11.13`, `calcard =0.3.14`, `libdav =0.11.2`, `opendal-* =0.59.5`,
  keyring stores `=1.0.1`. GPUI has no current official crates.io release, so ksic
  rides Longbridge's `gpui-pre` snapshots; upgrades are dedicated tasks (D-0003, D-0035).
- `vendor/zorite-editor/`, `vendor/gpui-pre-wgpu/`, `vendor/wgpu-hal/` and
  `vendor/gpui-pre-linux/` carry small ksic patches, each with a `PATCH.md` to re-apply on
  a bump (D-0044, D-0050, D-0057, D-0060, D-0071).
- `ratex-*` `=0.1.16` typeset math (D-0060); they bump together, as one task.
- `hayro =0.10.0` rasterises PDF pages in-process, pure Rust with no GPU or native
  library (D-0068); it is exact-pinned and bumps as its own task.
- TLS is rustls with `ring` only; `scripts/check.sh` fails if `openssl-sys` or
  `aws-lc-sys` enter the tree. Licences and advisories are enforced by `deny.toml`.
- Remote sync (CalDAV, WebDAV, Google Drive) is dormant (D-0034): compiled and tested
  only with `--all-features`, unreachable from the app.

## Tests and checks

`./scripts/check.sh` runs fmt, clippy `-D warnings`, nextest and doctests with all
features, `cargo machete`, `cargo deny`, `cargo audit`, the task board and the TLS
policy. CI runs it on Linux only. Domain crates test next to the code or in
`tests/`; parsers and round-trips use `proptest`; UI view models use
`#[gpui_kit::test]` in `app-ui/src/shell/tests/`. Speed and memory measurements are
logged in [PERFORMANCE.md](PERFORMANCE.md) and [RAM.md](RAM.md).

## Known technical limits

- GPUI distribution is unofficial and churns; keep it behind `app-ui` and pinned.
- Linux needs Vulkan (GL fallback only when no Vulkan adapter exists).
- The editors paint their own text and expose nothing to screen readers.
- Reminders fire only while the app is running.
- The PDF viewer is read-only and has no text selection or search; encrypted PDFs report
  an error rather than prompting for a password.
- Split view is one split pane per window with an equal, fixed divider; torn-off windows
  are not reopened on restart, and only the original window saves `workspace.json`.
- The web build exposes nothing to screen readers, like the editors, has no git, file
  watcher or reminder pop-ups, and is tested in Chromium only (Firefox and Safari: unchecked).
- macOS and Windows are not built or tested in CI and are not used by anyone yet.
