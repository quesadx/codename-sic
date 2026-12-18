# ksic — product

<!-- impeccable:product-schema 1 -->

**One-liner:** a fast, local-first desktop workspace for Markdown notes, a plain `.ics`
calendar whose events can link to notes, and the Garden.

## Platform

desktop (native; Rust/GPUI, Linux-first, CI on Linux only)

## Users

Students who code, and developers, who keep notes in Markdown: a semester of courses
with a weekly timetable and deadlines. They want Obsidian-compatible files without a web
app, and a calendar that stays close to the notes.

## Product Purpose

A fast, local-first desktop workspace for Markdown notes, a plain `.ics` calendar and
the Garden in one vault. The current release is a public preview (0.1.0-preview): safe
with your files and honest about what is missing; README lists the known limits.

**Core loop:** Open a vault → jump to a note by fuzzy search → write and link → put the
lecture or exam in the calendar and link it to its note → see today's events on Home and
the note's events in its right panel → watch the vault grow in the Garden.

## Positioning

Native Rust desktop rendering (GPUI, no webview or browser stack) over
Obsidian-compatible Markdown files, with the calendar kept as plain `.ics` files in the
same vault. Local-first: works offline, no account, no telemetry; SQLite is a disposable
index and the files stay the truth. Projects, tasks and capture were cut (D-0064): a
note is the unit, and an event points at the note it belongs to.

## Operating Context

Developers work in existing git repositories of `.md` files, often created in Obsidian
(`.obsidian/` preserved but ignored). A vault is a folder created or chosen in the
first-run setup, passed as the first argument, or set in `settings.json`; per-vault
settings and `keymap.json` live in `<vault>/.ksic/`, with the config directory
(`$XDG_CONFIG_HOME/ksic`, `$KSIC_CONFIG_DIR` overrides) as fallback. The calendar reads a
vault `calendar/` folder as a vdir collection of `.ics` files. Development and primary
verification run on NixOS/GNOME/Wayland inside the Nix dev shell; CI runs Ubuntu only. GNOME blocks screenshots on the Wayland host, so UI evidence is
captured under X11.

## Capabilities and Constraints

### Surfaces

- **Vault and notes:** open any folder of `.md` files; wikilinks, embeds, callouts,
  tags, frontmatter, attachments; `.obsidian/` preserved but ignored.
- **Editor:** raw/code mode and an Obsidian-style live preview; quick, no webview.
  `ctrl-f` finds in the note; typing `[[` offers matching notes.
- **Search:** full-text plus identifier/substring search; command palette and quick
  switcher on the same matcher.
- **Navigation:** the sidebar is the vault tree, with muted icons for folders, notes,
  drawings and every other file the vault holds; common file types get their own icon.
  Opening a `.pdf` opens the PDF viewer tab; a file ksic cannot open adds a tab that says
  the type is not supported. Everything else opens as a tab (Home, Calendar, Garden,
  drawings, PDFs, unsupported files).
  The rail has four view cells with the sidebar toggle and the three create actions
  pinned below; the tabs restore on reopen. View > Show file extensions (and the palette
  command `Toggle file extensions`) reveals `.md` and `.svg` suffixes across the tree,
  tabs, Home, quick switcher, search paths, link completion and backlinks. Home answers
  "what now?": today's events and recent notes.
- **Calendar:** local vdir `.ics` calendars in one tab, month and week grids with the
  Day panel beside them (the day's events), multi-day events,
  reminders while the app runs, ICS import/export. The event form sets a repeat
  (daily to yearly; a rule it cannot name shows as Custom and is left untouched) and a
  reminder, reads times like `2pm`, and an end before the start means the next day.
  Deleting an event moves its file to the vault trash. An event may link to one note
  through a grouped picker; an older folder link is kept and reads as not found. Events carry free-text categories,
  and the calendar filters by them. Recurring events expand into every occurrence (up to 1,000 per file) and are marked `↻`. CalDAV sync is
  deferred (D-0034) and not compiled by default (`caldav` feature).
- **PDF viewer:** `.pdf` files open in a native tab without a webview or native PDF
  library: pages render lazily off the UI thread, only the visible pages at the current
  zoom, with keyboard zoom and scrolling, a page indicator, and an error + Retry for bad
  files. Read-only; no text selection/search or password prompt yet.
- **Garden:** the vault as a garden: each note grows a plant in its folder's bed (a
  rose, a lily or a sunflower, by its name), links are leaves and edits are colour, with
  a time-of-day light (`garden_time`) and a wind that follows the date (still days,
  windy days; View > Garden wind turns it off).
- **Habits:** a daily note (`ctrl-alt-d`, `daily_folder`), notes from a `Templates/`
  folder (`{{title}}`, `{{date}}`), and a note's right panel lists its upcoming events, and a note can reference an event
  from the right-click menu (`Insert event reference`).
- **Command palette:** every command reachable by keyboard. Settings opens `settings.json`
  and `keymap.json`, creating a commented starter when missing; the window title names the
  open note, the vault and unsaved changes; `ksic --version` and `--help` print and exit.
  Palette rows show their key; the window reopens at its size and place; `f11` toggles
  full screen; settings and keymap mistakes show a warning. The `ksic` CLI uses the
  configured vault when `--vault` is not given.

### Data rules

- Markdown and iCalendar files are the truth; the SQLite index is disposable. Other
  state is JSON in the vault's `.ksic/`; only `workspace.json` is disposable.
- An event's optional link is one vault-relative note path stored in its `.ics`.
  Renaming or moving the note updates the link (D-0052); a link the vault no longer has
  stays in the file as a recoverable stale link.
- Event categories are standard iCalendar `CATEGORIES` values in the same `.ics`; the
  filter is derived from the loaded events, not from a separate registry.
- Remote sync, when it returns, must produce conflict copies rather than silent
  overwrites.
- No telemetry; no account required.

### Non-goals for v1

Mobile, real-time collaboration/CRDT, a plugin runtime (reserve the boundary only), a web
version, telemetry, bundled cloud storage, and built-in remote sync until after v1.

Technical constraints live in [AGENTS.md](../AGENTS.md) and
[ARCHITECTURE.md](ARCHITECTURE.md): exact dependency pins, rustls with ring
only, permissive licences only, no `unsafe`, and secrets
only from the OS keyring with an environment fallback.

## Brand Commitments

- Name `ksic`, written lowercase; icon from `resources/branding/ksic/` and desktop
  entry at `resources/ksic.desktop`.
- Zed-like keyboard-first editing is a binding UX reference, with quiet chrome: a dense,
  neutral interface whose content is the hierarchy, and one accent colour.

## Evidence on Hand

- Real vault notes and task records (work items) throughout `docs/`; decisions in
  `docs/decisions/`.
- `resources/branding/ksic/` and `resources/ksic.desktop` for packaging.
- GPUI smoke evidence in `docs/archive/spikes/gpui-smoke.md`.
- No testimonials, customer logos, benchmarks, pricing, or marketing screenshots exist;
  do not fabricate them. The licence is MIT.

## Product Principles

- Keyboard first: palette, quick switcher, and keybindings for every frequent action.
- Instant: no spinners for local work; search and switching feel immediate.
- Content is the hierarchy: dense, neutral chrome, no ornament competing with the work.
- Local-first: the app works offline and reads plain files; v1 has no remote sync.
- Predictable data: save is explicit and atomic; external changes are detected, never
  clobbered.

## Accessibility & Inclusion

Keyboard-first is the confirmed accessibility requirement: every frequent action is
reachable without a pointer. No formal standard (WCAG or platform accessibility API
support) has been set for the native UI; do not claim compliance.
