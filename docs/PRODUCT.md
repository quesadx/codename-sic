# ksic — product

<!-- impeccable:product-schema 1 -->

**One-liner:** a fast, local-first desktop workspace where Markdown notes, tasks,
calendar and projects share one vault.

## Platform

desktop (native; Rust/GPUI, Linux-first, CI on macOS and Windows)

## Users

Developers who already keep notes in Markdown and work in git repositories. They want
Obsidian-compatible files without a web app, plus tasks, calendar and project context
that stay close to the notes.

## Product Purpose

A fast, local-first desktop workspace where Markdown notes, tasks, calendar and
projects share one vault. Success for v1 is an installable editor with full-text search
and wikilink navigation; tasks, calendar and projects ship before it.

**Core loop:** Open a vault → jump to a note by fuzzy search → write and link → turn a
line into a task → see it in Tasks by due and the Calendar Day list → link an event to
the project folder, note or folder it belongs to → keep the note, its tasks and events
in a project folder with an optional repository link.

### Release cuts

- **v0.1:** M0–M2 — open a vault, browse/search notes, edit and save with preview.
- **v0.2:** M3–M4 — tasks, due-date groupings, local calendar, ICS.
- **v0.3:** M5 — linked repositories, then M10 rebuilds projects as vault folders
  before the first public release.
- **v1.0:** M7 + M10 + M11 + M12 — installable editor with search and wikilinks, folder
  projects, one Tasks pane with By project / By due, a Calendar Day list on the same date
  axis, and a course workspace where events link to a vault path. Live Preview (M9) is
  post-release; exports, updater, extra packaging and remote sync are post-v1.

## Positioning

Native Rust desktop rendering (GPUI, no webview or browser stack) over
Obsidian-compatible Markdown files, with tasks, calendar and projects kept as plain
files in the same vault. Local-first: works offline, no account, no telemetry; SQLite
is a disposable index and the files stay the truth.

The twist is the combination: project folders group their notes, tasks and linked events
and can point at a repository that stays outside the vault, while tasks and calendar
events share one date axis. A semester is just a folder holding course project folders,
so the structure needs no separate term or course entity. The files remain portable even
when the code does not move.

## Operating Context

Developers work in existing git repositories of `.md` files, often created in Obsidian
(`.obsidian/` preserved but ignored). A vault is a folder created or chosen in the
first-run setup, passed as the first argument, or set in `settings.json`; config lives
in `$XDG_CONFIG_HOME/ksic` (`$KSIC_CONFIG_DIR` overrides), and `keymap.json` rebinds
actions. The calendar reads a
vault `calendar/` folder as a vdir collection of `.ics` files. Development and primary
verification run on NixOS/GNOME/Wayland inside the Nix dev shell; CI runs Ubuntu,
macOS and Windows. GNOME blocks screenshots on the Wayland host, so UI evidence is
captured under X11.

## Capabilities and Constraints

### Surfaces

- **Vault and notes:** open any folder of `.md` files; wikilinks, embeds, callouts,
  tags, frontmatter, attachments; `.obsidian/` preserved but ignored.
- **Editor:** raw/code mode and an Obsidian-style live preview; quick, no webview.
- **Search:** full-text plus identifier/substring search; command palette and quick
  switcher on the same matcher.
- **Tasks:** Markdown checkboxes with inline metadata (due, scheduled, priority); one
  pane grouped by project folder or by due date; due-date editing; VTODO mapping.
- **Calendar:** local vdir `.ics` calendars, month and week grids, a Day list that pairs
  events with open tasks due that day, multi-day events, reminders while the app runs,
  ICS import/export. An event may link to one project folder, folder or note through a
  grouped picker; the Day list shows the link's leaf and opens the note or project.
  Events carry free-text categories, and the calendar filters by them. Recurrence is
  marked, not expanded: only the stored occurrence is shown. CalDAV sync is deferred
  (D-0034).
- **Projects:** a vault folder with a `_project.md` marker and one optional `repo:`
  path; the page is the folder's work surface — upcoming linked events, open tasks, a
  closed-task count, the repository path with Open, and the actions to add work. A
  semester is a plain folder containing course project folders. The Notes tree is the
  index and marks project folders.
- **Command palette:** every command reachable by keyboard.

### Data rules

- Markdown and iCalendar files are the truth; the SQLite index is disposable.
- Tasks and project membership live in the files, not only in the database; a project
  is a folder, so moving a note changes its project.
- An event's optional link is one vault-relative path stored in its `.ics`; the event
  belongs to the nearest project folder containing that path. Renaming a target leaves a
  recoverable stale link rather than rewriting the calendar behind the user's back.
- Event categories are standard iCalendar `CATEGORIES` values in the same `.ics`; the
  filter is derived from the loaded events, not from a separate registry.
- Remote sync, when it returns, must produce conflict copies rather than silent
  overwrites.
- No telemetry; no account required.

### Non-goals for v1

Mobile, real-time collaboration/CRDT, a plugin runtime (reserve the boundary only), a web
version, telemetry, bundled cloud storage, and built-in remote sync until after v1.

Technical constraints live in [AGENTS.md](../AGENTS.md) and
[stack_revision_2.md](../stack_revision_2.md): exact dependency pins, rustls with ring
only, permissive licences only, no `unsafe`, read-only git integration, and secrets
only from the OS keyring with an environment fallback.

## Brand Commitments

- Name `ksic`, written lowercase; icon from `resources/branding/ksic/` and desktop
  entry at `resources/ksic.desktop`.
- Zed-like keyboard-first editing is a binding UX reference, with quiet chrome: a dense,
  neutral interface whose content is the hierarchy, and one accent colour.

## Evidence on Hand

- Real vault notes and task records throughout `docs/`; decisions in `docs/decisions/`.
- `resources/branding/ksic/` and `resources/ksic.desktop` for packaging.
- GPUI smoke evidence in `docs/spikes/gpui-smoke.md`.
- No testimonials, customer logos, benchmarks, pricing, or marketing screenshots exist;
  do not fabricate them. The licence is TBD.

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
