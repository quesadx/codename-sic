<p align="center">
  <img src="resources/branding/ksic/original/vector/ksic_original.svg" alt="ksic icon" width="96">
</p>

# ksic

A local-first, keyboard-driven desktop workspace where Markdown notes, tasks, calendar
and projects share one vault. Native Rust on GPUI: no web view, no account, no
telemetry. Your notes stay plain `.md` files (Obsidian-compatible); events are plain
`.ics` files; the SQLite index is disposable.

> **Preview.** This is an early public preview for Linux via Nix. It is safe with your
> files (atomic writes, deletes go to the vault's `.trash/`, read-only files are left
> alone), but it is not feature-complete. Back up your vault anyway, and please
> [report what breaks](../../issues/new/choose).

## What works

- **Notes:** fuzzy jump (`ctrl-p`), Live and Source editors, reading view (`f5`),
  `[[wikilinks]]` with completion and backlinks, renames that rewrite links, find in
  note, full-text search, daily notes, tabs.
- **Tasks:** Obsidian Tasks syntax (`- [ ] … 📅 2026-12-18 ⏫`). One Tasks tab with Today,
  Upcoming, Overdue, No date and Done; toggle and set dates from the list; one capture
  prompt (`ctrl-n`) that reads `Call mom fri`, `Lab wed 10:00-12:00`, `next week`.
- **Calendar:** month and week grids with a Day list of events and due tasks; repeat
  and reminder; location and notes; UTC and time-zone events show at your local time;
  ICS import and export.
- **Drawings:** right-click a folder, *New drawing…*. Rectangles, diamonds, ellipses,
  straight/curved/elbow arrows (with per-end heads and labels) that stay attached to their
  shapes, multi-point lines, pen, text (multi-line, sans/mono/serif, S-XL, alignment) and
  labels; stroke/background colours, dash styles, opacity, hatch/cross-hatch fills, rotation,
  flip, snapping/grid, align, groups and flowchart/UML stencils; hand and eraser tools,
  copy/cut/paste, layers, a context properties panel and shortcut help. A drawing is a plain
  `.svg` that opens in any browser or editor and that ksic reopens for editing; it saves
  itself. Boards of 100,000 elements pan on cached raster tiles. `![](drawing.svg)` shows it
  in a note; the export popover writes PNG (1x/2x/3x, transparent/white/theme, selection
  only, copy to clipboard) or a clean SVG for sharing.
- **Projects:** a project is a folder in `.ksic/projects.json` or a git repository; its
  hub lists its notes, tasks, linked events and read-only git status.

## Performance

Lightweight and fast is a feature. Measured on a Ryzen 5 7530U, release build, a
5,000-note vault:

| | |
|---|---:|
| Launch to first frame | 170 ms |
| Idle CPU | < 1% |
| Private memory (`RssAnon`), idle / after switching views | 25 / 31 MB |
| Frame time, 10 KB / 200 KB note | 0.8 / 7.4 ms |

Every number, method and change is in [docs/PERFORMANCE.md](docs/PERFORMANCE.md) and
[docs/RAM.md](docs/RAM.md).

## Install (Linux, Nix)

```sh
nix run github:quesadx/ksic -- ~/notes   # try it without installing
nix profile add github:quesadx/ksic      # install `ksic`
ksic ~/notes
```

Prebuilt packages live in the `ksic` Cachix cache. Nix asks before using a flake's cache:
answer yes, pass `--accept-flake-config`, or run `cachix use ksic` once. Otherwise the
first run compiles for about 15 minutes.

From a clone, `./scripts/install.sh` builds and installs `ksic` into `~/.local/bin`
with a desktop entry and icon (`update` and `uninstall` too); see
[Run and install](#run-and-install).

## Known limits

- Remote sync (WebDAV/Nextcloud, Google Drive, CalDAV) is off in this build
  ([D-0034](docs/decisions/0034-remote-sync-dormant.md)).
- No HTML/ICS-per-note/CSV/PDF/DOCX export, no updater, no AppImage or platform
  installers: Nix on Linux only. macOS and Windows are not built in CI and are untested.
- Repeating tasks (`🔁`) are not repeated; completing one just closes it. Imported
  calendar tasks (VTODO) are kept but not shown. Of the Obsidian Tasks fields only `📅`,
  `⏳` and priorities are read: `✅`, `🛫` and `➕` stay in the title, completing a task
  writes no `✅` date, and only `[ ]`, `[x]` and `[-]` count as tasks.
- Editing one occurrence of a repeating event is not supported yet (skip it, or edit the
  whole series). A series with moved occurrences, common in Google and Outlook exports,
  cannot be edited at all yet, only skipped or deleted. Repeating events show up to two
  years either side of today. New events are in floating local time; there is no
  time-zone picker, and Windows zone names (`W. Europe Standard Time`) show as written
  and do not remind.
- Notes must be UTF-8; other encodings open read-only with an error.
- The note editor exposes no text to screen readers; no editor splits, graph view,
  plugins or mobile app.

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

Agents run the app under Xephyr, a nested X server on a private display, so parallel
sessions never fight over window focus, input or screenshots. Start one per shell and
point the app and every X11 tool at it:

```sh
export DISPLAY=:$(( 100 + $$ % 100 ))   # private display, derived from this shell
DISPLAY=:0 nix shell nixpkgs#xorg-server -c Xephyr "$DISPLAY" -screen 1440x900 -ac -noreset &
env -u WAYLAND_DISPLAY nix develop -c cargo run -p app-ui -- /tmp/opencode/vault &
WID=$(xdotool search --sync --name 'ksic$')   # title: <tab> - <vault> - ksic
xdotool windowfocus --sync "$WID"       # Xephyr has no window manager
xdotool mousemove 900 700 click 1     # focus, then type without --window
xdotool key ctrl+p
nix shell nixpkgs#imagemagick -c import -window "$WID" /tmp/opencode/ksic.png
```

Xephyr nests inside the host's XWayland (`DISPLAY=:0`), so `xdotool` and ImageMagick
work even though the GNOME session blocks screenshots and key injection on the real
display. Kill the app and its Xephyr when the test is done. Running `cargo run -p
app-ui` on the host display is only for a human watching the real desktop. If Xephyr
still will not start after a couple of tries, do not block: keep polishing with tests
and logs, and record that UI evidence was skipped.

## Run and install

The flake builds a release binary with its runtime libraries, desktop entry and icon:

```sh
nix run .# -- ~/notes      # build and launch with a vault
nix profile add .#         # install `ksic` (older Nix: `nix profile install`)
ksic ~/notes
```

Or use the installer script, which puts `ksic` in `~/.local/bin` (or `$XDG_BIN_HOME`) and
its desktop entry and icon under `~/.local/share`:

```sh
./scripts/install.sh            # build and install
./scripts/install.sh update     # rebuild and overwrite the installed copy
./scripts/install.sh uninstall  # remove it
ksic ~/notes
```

Without a profile install, build once and run the absolute path:

```sh
nix build .#
$(pwd)/result/bin/ksic ~/notes
```

The vault argument is optional; without it the app uses `settings.json`.

## Configuration

The desktop app reads optional `settings.json` and `keymap.json` from `<vault>/.ksic/`,
falling back to the `ksic` config directory (`$XDG_CONFIG_HOME/ksic` on Linux, or
`$KSIC_CONFIG_DIR` when set). `.ksic/projects.json` holds the project registry and
`.ksic/workspace.json` the open tabs; only `workspace.json` is disposable.
The files support JSONC comments and trailing commas. Missing or broken files fall
back to defaults; a broken file, a wrong value, an unknown setting or keymap action shows
a warning when the vault opens. The app only creates a file from Settings › Open, and
never rewrites one it cannot parse.

```jsonc
// settings.json
{
  "vault": "~/notes",
  "theme": "light",
  "daily_folder": "Daily",        // daily notes: Daily/YYYY-MM-DD.md, ctrl-alt-d
  "repos_root": "~/code",         // Link repository lists the repos directly under it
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
  "tasks::ToggleAgenda": "ctrl-g",
  "tasks::QuickCapture": "ctrl-n",
  "calendar::ToggleCalendar": "ctrl-shift-c",
  "palette::Quit": "ctrl-q",
}
```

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
The tab shows the month or week grid with the selected day's events and due tasks beside
it; New event creates the folder on first save. An event can link to one project folder,
folder or note, and that project's hub lists it. A project is a folder in
`.ksic/projects.json` or holding a `.git`; its hub shows repository state read-only. See
[D-0021](docs/decisions/0021-calendar-views.md),
[D-0040](docs/decisions/0040-event-links.md) and
[D-0046](docs/decisions/0046-project-hub-registry.md).

## Docs

- [AGENTS.md](AGENTS.md) — rules and workflow for agents and contributors; start here.
- [docs/PLAN.md](docs/PLAN.md) — where the project is and what is next.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — crates, files on disk, main flows.
- [docs/PRODUCT.md](docs/PRODUCT.md) — product scope and UX principles.
- [docs/decisions/](docs/decisions/README.md) — why things are the way they are.
- `./scripts/status.sh` — current task board.

## Licence

MIT, see [LICENSE](LICENSE).
