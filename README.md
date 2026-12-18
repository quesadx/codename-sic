<p align="center">
  <img src="resources/branding/ksic/app/vector/ksic_app.svg" alt="ksic icon" width="96">
</p>

<h1 align="center">ksic</h1>

<p align="center">
  A fast, light, GPU-accelerated desktop workspace for Markdown notes, a plain .ics calendar,<br>
  SVG drawings and the Garden. Native Rust on <a href="https://www.gpui.rs">GPUI</a>.
  No web view, no account, no telemetry.
</p>

<p align="center">
  <a href="#key-points">Key points</a> ·
  <a href="#install">Install</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#drawings">Drawings</a> ·
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#known-limits">Known limits</a> ·
  <a href="#development">Development</a>
</p>

<p align="center">
  <img src="docs/screenshots/home.png" alt="ksic home: today's events and recent notes beside the note tree" width="900">
</p>

> [!WARNING]
> **Raw preview.** ksic is early, unfinished and rough. It is careful with your files
> (atomic writes, deletes go to `.trash/`, read-only files are left alone), but back up
> your vault and expect bugs. Please [report what breaks](../../issues/new/choose).
>
> **Built with AI tools.** ksic was developed with AI coding assistants as a tool. The
> author directs and reviews the work, and every change is recorded in `docs/tasks/`.

## Key points

- **GPU-accelerated.** The whole interface is drawn on the GPU through Vulkan by GPUI. No
  Electron, no browser engine.
- **Light.** Idles at about **10 MB** of private memory and under 0.1% CPU, with 6 wake-ups a second.
- **Fast.** The first frame is on screen **60 ms** after launch. Every change is measured
  against these numbers before it ships ([Performance](#performance)).
- **Files first.** Notes are plain `.md`, events are `.ics`, drawings are `.svg`. The SQLite
  index is disposable and your vault is never locked in.
- **Drawings in SVG.** Sketch diagrams next to your notes. A drawing is an ordinary `.svg`
  file that opens anywhere and stays editable in ksic ([Drawings](#drawings)).
- **375 themes.** Two of ksic's own and 373 base16 schemes, previewed live as you move
  through the list (View > Theme…). Drop in any base16 file to add your own
  ([Configuration](#configuration)). The picker takes a frame to open and a step to preview.
- **Private.** No account, no telemetry. Your notes stay on your machine.

## Install

Linux only. Pick the row that matches you:

| You are on | Use |
|---|---|
| NixOS | `nix run github:quesadx/ksic` |
| Arch, Fedora, Ubuntu... with Nix (AMD or Intel GPU) | `nix run github:quesadx/ksic#gl` |
| Arch, Fedora, Ubuntu... with Nix (NVIDIA driver) | [NVIDIA below](#nvidia-with-nix) |
| No Nix | [Flatpak below](#flatpak) |

### With Nix

Needs [Nix](https://nixos.org/download) with flakes enabled. Try it without installing
anything, or install it:

```sh
nix run github:quesadx/ksic -- ~/notes        # NixOS: try it
nix run github:quesadx/ksic#gl -- ~/notes     # other distros: try it
nix profile add github:quesadx/ksic#gl        # install `ksic` (drop `#gl` on NixOS)
ksic ~/notes
```

The first run downloads a prebuilt binary from the `ksic` Cachix cache. Answer `y` when Nix
asks to trust the flake's cache, or add `--accept-flake-config` to the command. Without
the cache Nix compiles ksic itself, about 15 minutes. (Nix also trusts it if you are in
`trusted-users` in `nix.conf`.)

**Why `#gl`?** Off NixOS, Nix cannot see your system GPU driver and ksic fails with
`Failed to create surface`. `#gl` runs ksic on Nix's own Mesa instead.

#### NVIDIA with Nix

`#gl` does not cover the proprietary NVIDIA driver. Wrap ksic with
[nixGL](https://github.com/nix-community/nixGL):

```sh
nix run --impure github:nix-community/nixGL -- nix run github:quesadx/ksic
```

### Flatpak

No Nix needed. Download `ksic-preview-<version>-x86_64.flatpak` from the
[latest release](https://github.com/quesadx/ksic/releases), then:

```sh
flatpak install --user ./ksic-preview-<version>-x86_64.flatpak
flatpak run io.github.quesadx.ksic
```

It also appears in your app launcher as ksic. To remove it:
`flatpak uninstall io.github.quesadx.ksic`.

### From a clone

```sh
./scripts/install.sh            # build and install to ~/.local/bin, with a desktop entry
./scripts/install.sh update     # rebuild and overwrite
./scripts/install.sh uninstall  # remove
nix run .# -- ~/notes           # or build and launch straight from the flake
```

macOS and Windows are untested. The vault argument is optional; without it ksic asks
for a vault on first start, then remembers it.

## Performance

Speed and memory are the first feature, not a later pass. Every number below is measured on
the release build by [`scripts/perf.sh`](scripts/perf.sh) (idle, 5-note vault, fat-LTO build,
private headless Wayland session on an AMD GPU with Vulkan, warm shader cache, median of 5 runs):

| | First build measured | Now |
|---|---:|---:|
| Launch to first frame | 137 ms | **60 ms** (-56%) |
| Private memory (`RssAnon`) | 16.8 MB | **9.8 MB**, about 10 MB (-42%) |
| Total resident, private plus file-backed | about 95 MB | **about 83 MB** |
| CPU to start (first 6 s) | 190-240 ms | **80 ms** |
| CPU at idle | under 0.2% | **under 0.1%**, 6 wake-ups a second |

Big notes and big vaults stay quick (release, steady frame and one typed character):

| Note | Repaint | Keystroke |
|---:|---:|---:|
| 20 KB | 1.0 ms | 1.6 ms |
| 200 KB | 1.8 ms | 7.0 ms |
| 1 MB | 7.2 ms | 33 ms |

The Garden lays out 5,000 notes in 35 ms (it was 543 ms), off the UI thread, and a zoom step
costs 0.6 ms. A cold shader cache makes the first launch slower (about 120 ms). Other GPUs and
operating systems are not measured yet. Method and history: [PERFORMANCE.md](docs/PERFORMANCE.md),
[RAM.md](docs/RAM.md).

### How it got this fast

Most of it is deleting work, not adding cleverness. The tricks, each recorded with its
measurement and a decision record:

- **One GPU instance, one driver.** The app used to build a throwaway Vulkan instance just
  to count adapters, and the loader opened all 13 installed drivers to list devices. Now it
  builds one instance and pins the loader to the installed GPU's driver: 137 to 77 ms
  ([D-0066](docs/decisions/0066-faster-gpu-start.md)).
- **Shaders compiled at build time.** One shader module instead of two, translated to SPIR-V
  by `build.rs`, so start-up no longer parses and validates 58 KB of WGSL: 77 to 65 ms
  ([D-0067](docs/decisions/0067-precompiled-shaders.md)).
- **A fixed-address binary.** A position-independent executable is patched by the loader at
  every start, and each patched page becomes private memory. Linking at a fixed address made
  those pages clean file pages: -3.4 MB of private memory
  ([D-0070](docs/decisions/0070-fixed-address-executable.md)).
- **Fewer threads, one allocator arena.** At most four background workers instead of one per
  CPU (about 41 KB each), a single glibc malloc arena and two-chunk tcache bins
  ([D-0071](docs/decisions/0071-cap-background-workers.md),
  [D-0056](docs/decisions/0056-one-malloc-arena.md)).
- **Nothing polls.** The vault watcher wakes the UI through a channel instead of a 250 ms
  poll, and the debouncer ticks at its timeout: idle wake-ups fell from 32 to 6 a second.
- **A small GPU footprint.** 4 MB memory blocks, smaller texture atlases and one Vulkan
  command buffer per batch took about 4 MB off idle GPU memory
  ([D-0069](docs/decisions/0069-smaller-gpu-blocks.md),
  [D-0057](docs/decisions/0057-vendored-wgpu-hal.md)).
- **Notes shape once.** An open tab keeps no second copy of its text, and text shaping is
  reused across frames, so a caret blink or a scroll stops re-laying-out the whole note
  (a 1 MB note's frame went from 31 to 7 ms). Scans that cannot match are skipped.
- **The Garden thinks off-thread.** Placement skips cells no bed can use, the world is laid
  out in the background, and a zoom step reuses the layout instead of recomputing it.
- **Measure first.** Each change above started as a profile (`perf`, `heaptrack`,
  `callgrind`), not a guess, and a rejected idea is logged with its number too.

To reproduce the table: `cargo build --release -p app-ui && scripts/perf.sh` (needs `sway`).

## Coming soon: ksic in your browser

The same app, running as WebAssembly. No server renders it and no web UI is rewritten: the
Rust and GPUI code is compiled to `wasm32-unknown-unknown`, bound with `wasm-bindgen`, and
drawn on one `<canvas>` through WebGPU (WebGL2 fallback). Your vault opens over WebDAV from
your own Nextcloud. Work in progress: a sample vault today (see [Web build](#web-build)).

<p align="center">
  <img src="docs/screenshots/web.png" alt="ksic running in Chromium at localhost:8765, compiled to WebAssembly" width="900">
</p>

## Keys

| | |
|---|---|
| `ctrl-p` | Jump to a note |
| `ctrl-shift-p` | Command palette |
| `ctrl-shift-c` | Calendar |
| `ctrl-alt-d` | Daily note |
| `f5` | Reading view |

Every binding can be changed in [`keymap.json`](#configuration).

## Drawings

Sketch diagrams next to your notes. A drawing is an ordinary `.svg` file in your vault, so
it opens in any browser, image viewer or editor, shows inside a note with
`![](diagram.svg)`, and stays editable: ksic stores the scene inside
the file and reopens it exactly. No export step, no proprietary format.

<p align="center">
  <img src="docs/drawings/showcase.svg" alt="A drawing made in ksic: rounded, hatched and rotated shapes, attached arrows with labels, pen lines and text in three fonts" width="900"><br>
  <sub>This image is the saved file, <a href="docs/drawings/showcase.svg"><code>showcase.svg</code></a>, drawn on GitHub as is.</sub>
</p>

- **Shapes:** rectangles (square or rounded), ellipses, diamonds, lines and free pen
  strokes, with solid, dashed or dotted strokes, hatch and cross-hatch fills, opacity and
  rotation.
- **Arrows that stay attached:** straight, curved or elbow, with arrowheads, dots and bars
  at either end. Snap one to a box and it follows when the box moves.
- **Text** in sans, serif or mono, inside shapes or on its own, in any size.
- **Layer order, grouping, a snap grid and undo**, and a PNG or SVG export when you want a copy outside the vault.

Try it in the [example vault](examples/vault/Drawings): open `Showcase.svg` and change
anything. Drawing screenshots are under [Screenshots](#screenshots).

## Features

| | |
|---|---|
| **Math** | LaTeX math typeset live in your notes, inline (`$A = LU$`) and as blocks (`$$…$$`). Click a formula to edit it visually: type `/` for a fraction, `^` for a power, `_` for an index, or pick structures, Greek letters, operators and arrows from a palette. The plain LaTeX stays visible below the preview |
| **Notes** | Live and Source editors, reading view, `[[wikilinks]]` with backlinks and link-rewriting renames, full-text search, daily notes, tabs |
| **Calendar** | Plain `.ics` files: month and week grids, repeats, reminders, time zones, ICS import and export. An event can link to the note it belongs to |
| **Drawings** | Shapes, attached arrows, pen, text, layers; every drawing is a plain `.svg` any viewer shows and ksic reopens for editing; PNG and SVG export. [More](#drawings) |
| **PDF viewer** | `.pdf` files open in a native tab: pure-Rust lazy page rendering off the UI thread, fit width, zoom, page indicator and bounded page cache; read-only |
| **Garden** | Your vault as isometric beds of roses, lilies and sunflowers (one per note, by its name), arranged on a grid, graded by time of day |

## Screenshots

<table>
  <tr>
    <td><img src="docs/screenshots/math.png" alt="A formula sheet with typeset math"><br><sub>Math, typeset live in a note</sub></td>
    <td><img src="docs/screenshots/math-editor.png" alt="The visual math editor"><br><sub>Math, the visual editor with its symbol palette</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/calendar.png" alt="Month calendar"><br><sub>Calendar, month view with the day list</sub></td>
    <td><img src="docs/screenshots/calendar-event.png" alt="New event form"><br><sub>New event form</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/drawing.png" alt="Drawing with the pen panel"><br><sub>Drawings, pen panel</sub></td>
    <td><img src="docs/screenshots/drawing-menu.png" alt="Drawing with the View menu open"><br><sub>Drawings and the View menu</sub></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/garden.png" alt="The Garden"><br><sub>Garden</sub></td>
    <td><img src="docs/screenshots/garden-arrange.png" alt="Arranging Garden beds"><br><sub>Garden, arranging beds</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/garden-dusk.png" alt="The Garden at dusk"><br><sub>Garden at dusk</sub></td>
  </tr>
</table>

## Known limits

- Remote sync (WebDAV, Google Drive, CalDAV) is off in this build
  ([D-0034](docs/decisions/0034-remote-sync-dormant.md)).
- Linux via Nix only: no updater, AppImage or installers (Flatpak bundle only), and no HTML, PDF or DOCX export.
- Calendar: editing a single occurrence of a repeating event is not supported, and new
  events use floating local time with no time-zone picker.
- Notes must be UTF-8; other encodings open read-only.
- PDFs are view-only: no text selection or search, and encrypted PDFs show an error
  instead of asking for a password.
- No screen-reader text in the note editor, editor splits, graph view, plugins or mobile app.
- Split view is one fixed half-pane per window; torn-off windows are not restored on restart.

## Development

The dev shell is pinned with Nix (nixos-unstable input, 26.11 pre-release) and provides Rust 1.100.0,
cargo-nextest, cargo-deny, and the native libraries GPUI needs:

```sh
nix develop
./scripts/check.sh
cargo run -p app-cli -- --version
cargo run -p app-ui        # GPUI smoke window
run-with-toolbar           # same, forcing the in-app window bar
```

Without an interactive shell:

```sh
nix develop -c ./scripts/check.sh
```

### Web build

The workspace also runs in a browser (D-0058, work in progress: a sample vault today, your
Nextcloud next). In the dev shell:

```sh
run-web                    # build the bundle and serve http://localhost:8765/
run-web --release          # the optimised 36 MB build (about 15 minutes cold)
KSIC_NEXTCLOUD_URL=https://cloud.example.com run-web   # also forward /dav/ to your Nextcloud
```

`KSIC_WEB_PORT` changes the port. The forwarding exists because a browser may only call
the site that served the page; credentials pass through in each request and are never
logged. Without Nix: `scripts/build-web.sh` then `scripts/dev-serve.py`.

### UI testing

<details>
<summary>Driving the app and taking screenshots (agents and the README)</summary>

`scripts/ui.sh` runs the real app on its own nested Xephyr display, so parallel sessions
never fight over focus, input or screenshots (the GNOME session blocks them on the real
display). It builds the app, opens a scratch copy of `examples/vault`, and needs nothing
but Nix:

```sh
scripts/ui.sh up                 # build, start Xephyr + app (about 2 s once built)
scripts/ui.sh key ctrl+shift+p   # press keys, then wait for the screen to settle
scripts/ui.sh type "garden"
scripts/ui.sh shot garden.png    # a 1920x1080 PNG; the path is printed
scripts/ui.sh down
```

`click`, `drag`, `scroll`, `status` and `log` exist too, and `batch` runs one command per
stdin line. Run `scripts/ui.sh` with no arguments for the options (`UI_SIZE`, `UI_ZOOM`,
`UI_PROFILE`, `UI_SESSION`). If Xephyr will not start after a couple of tries, do not
block: keep polishing with tests and logs, and record that UI evidence was skipped.

**Refreshing the README screenshots** is one command, about 40 seconds:

```sh
scripts/screenshots.sh           # every shot in docs/screenshots/, 1920x1080
scripts/screenshots.sh garden    # only some scenes: home math calendar drawing garden
```

Each scene starts a fresh app on a scratch copy of the example vault with a fixed tab
strip, zoom and Garden hour, so two runs give the same pictures. Files are replaced only
after every scene worked, and a step that did nothing (a shot identical to the previous
one) fails the run. Look at the result before committing. `web.png` is a browser capture
and is not part of it. When the UI changes, the places to touch are the scenes and the
`CLICK_*` constants at the top of the script.

</details>

## Configuration

The desktop app reads optional `settings.json` and `keymap.json` from `<vault>/.ksic/`,
falling back to the `ksic` config directory (`$XDG_CONFIG_HOME/ksic` on Linux, or
`$KSIC_CONFIG_DIR` when set). `.ksic/workspace.json` holds the open tabs and is
disposable.
The files support JSONC comments and trailing commas. Missing or broken files fall
back to defaults; a broken file, a wrong value, an unknown setting or keymap action shows
a warning when the vault opens. The app only creates a file from Settings › Open, and
never rewrites one it cannot parse.

```jsonc
// settings.json
{
  "vault": "~/notes",
  "theme": "light",               // or a scheme id such as "nord" (View > Theme…, 373 bundled)
  "daily_folder": "Daily",        // daily notes: Daily/YYYY-MM-DD.md, ctrl-alt-d
  "editor_font_size": 14,         // editor text size in px (8-32)
  "garden_time": "auto",          // Garden light: auto (clock), dawn, day, golden, dusk, night or "18:30"
  "garden_daylight": 100,         // 0 turns the Garden's time-of-day colour off
}
```

```jsonc
// keymap.json
{
  "palette::OpenNotes": ["ctrl-p", "ctrl-o"],
  "palette::OpenCommands": "ctrl-shift-p",
  "note::NewNote": "ctrl-shift-n",
  "note::SaveNote": "ctrl-s",
  "note::ToggleSource": "ctrl-shift-m",
  "note::FindInNote": "ctrl-f",
  "note::OpenDailyNote": "ctrl-alt-d",
  "calendar::ToggleCalendar": "ctrl-shift-c",
  "palette::Quit": "ctrl-q",
}
```

<details>
<summary>More on settings, editing and the calendar</summary>

A relative vault path resolves against the config directory. A vault passed as the
first command-line argument overrides `settings.json`. Keymap entries replace the
defaults for that action; an empty array disables it. See
[D-0013](docs/decisions/0013-settings-keymap.md) for the accepted syntax and limits.

In note tabs, `f5` opens the reading view and returns to the previous editing mode;
`note::ToggleSource` (`ctrl-shift-m`) switches Live and Source on the same buffer. The
caret's Markdown formatting markers reveal for editing and hide again outside the
construct; View > Readable line width centers note text (on by default). The Live
editor also uses `ctrl-b`/`ctrl-i`/`ctrl-u`/`ctrl-e` for bold, italic, underline
and inline code, and `ctrl-shift-x`/`ctrl-shift-h` for strikethrough and highlight.
Clicking a `[[wikilink]]` opens its note, creating it once when missing, and a `#tag`
searches for the tag;
`[text](url)` clicks open `http(s)` links externally and local `.md` links in the
vault. `ctrl-enter` follows the link at the caret and `ctrl-shift-enter` opens the
selected note in a new tab; an inline link click replaces the active tab because the
editor's link events carry no modifiers. `ctrl-w` closes the active tab and
`ctrl-tab`/`ctrl-shift-tab` cycle the open tabs. Renaming or moving a note or folder
rewrites the `[[wikilinks]]` and local `.md` links that pointed at it; if an affected
note has unsaved changes, save it first.

The Live and Source editors paint their own text and expose no accesskit text node, so
a screen reader cannot read the note body; keyboard-first actions remain the
accessible path, and the reading view is a visual fallback rather than a screen-reader
one (M9 known limit).

Remote sync (WebDAV/Nextcloud, Google Drive, CalDAV) is not available in this build.
Old `sync` and `caldav` settings are ignored with a warning; see
[D-0034](docs/decisions/0034-remote-sync-dormant.md).

Zoom the whole UI with `ctrl-=` (or `ctrl-+`) and `ctrl--`; `ctrl-0` resets it. The
zoom is kept in the app state directory, not in `settings.json`. Editor text size is
separate: `ctrl-shift-=` and `ctrl-shift--` change it (View > Increase/Decrease editor
font size, with Reset), and the `editor_font_size` setting in `settings.json` keeps it
between launches.

The desktop calendar reads the vault's `calendar/` folder as a vdir collection (one
`.ics` file per event); it opens as a tab from the rail, and `ctrl-shift-c` toggles it.
The tab shows the month or week grid with the selected day's events beside it; New
event creates the folder on first save. An event can link to one note, and that note's
right panel lists it. Right-click in a note and choose Insert event reference to link
the other way; clicking that link opens the event. Projects, tasks and capture were removed; see
[D-0021](docs/decisions/0021-calendar-views.md),
[D-0040](docs/decisions/0040-event-links.md) and
[D-0064](docs/decisions/0064-notes-calendar-garden.md).

</details>

## Docs

- [AGENTS.md](AGENTS.md) — rules and workflow for agents and contributors; start here.
- [docs/PLAN.md](docs/PLAN.md) — where the project is and what is next.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crates, files on disk, main flows.
- [docs/PRODUCT.md](docs/PRODUCT.md) — product scope and UX principles.
- [docs/decisions/](docs/decisions/README.md) — why things are the way they are.
- `./scripts/status.sh` — current task board.

## Contributing

I'm open to collaboration and still learning, so be patient with me. Pull requests,
issues, ideas and bug reports are all welcome. You can also fork it and do whatever you
like with it (it's MIT). For anything big, open an issue first so we can talk it through.
[AGENTS.md](AGENTS.md) has the workflow and `./scripts/check.sh` is the quality gate.

## Licence

MIT, see [LICENSE](LICENSE). Use, modify and sell it freely, but keep the copyright notice
and licence text in every copy or substantial portion. If you build on ksic, I'd also
appreciate a mention and a link back to this repository.

The bundled colour themes are the base16 schemes of
[tinted-theming/schemes](https://github.com/tinted-theming/schemes) (MIT); their authors
and licence are in [app-ui/assets/themes/CREDITS.md](app-ui/assets/themes/CREDITS.md).
