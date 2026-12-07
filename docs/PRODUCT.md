# sic — product

**One-liner:** a fast, local-first desktop workspace where Markdown notes, tasks,
calendar and projects share one vault.

## User

Developers who already keep notes in Markdown and work in git repositories. They want
Obsidian-compatible files without a web app, plus tasks, calendar and project context
that stay close to the notes.

## Core loop

Open a vault → jump to a note by fuzzy search → write and link → turn a line into a
task → see it in the agenda/calendar → track it in a project linked to a repo.

## Surfaces

- **Vault and notes:** open any folder of `.md` files; wikilinks, embeds, callouts,
  tags, frontmatter, attachments; `.obsidian/` preserved but ignored.
- **Editor:** raw/code mode and an Obsidian-style live preview; quick, no webview.
- **Search:** full-text plus identifier/substring search; command palette and quick
  switcher on the same matcher.
- **Tasks:** Markdown checkboxes with inline metadata (due, scheduled, priority,
  project, repo, follow-up); agenda and filtered views; VTODO for CalDAV.
- **Calendar:** local vdir `.ics` calendars, month/week/agenda views, recurring events,
  reminders while the app runs, subscriptions, ICS import/export, CalDAV sync.
- **Projects:** a note with frontmatter (status, milestones, owners, linked repos);
  list, kanban and timeline views; GitHub/GitLab follow-ups.
- **Command palette:** every command reachable by keyboard.

## UX principles (Zed-like)

- Keyboard first: palette, quick switcher, and keybindings for every frequent action.
- Instant: no spinners for local work; search and switching feel immediate.
- Quiet chrome: dense, neutral interface; content is the hierarchy. One accent colour.
- Native rendering: no webview, no browser stack.
- Local-first: the app works offline and reads plain files; cloud is opt-in per vault.
- Predictable data: save is explicit and atomic; external changes are detected, never
  clobbered.

## Data rules

- Markdown and iCalendar files are the truth; the SQLite index is disposable.
- Tasks and project metadata live in the files, not only in the database.
- Sync conflicts produce conflict copies rather than silent overwrites.
- No telemetry; no account required.

## Release cuts

- **v0.1:** M0–M2 — open a vault, browse/search notes, edit and save with preview.
- **v0.2:** M3–M4 — tasks, agenda, local calendar, ICS.
- **v0.3:** M5–M6 — projects, git/forge, CalDAV, cloud sync.
- **v1.0:** M7 — installable editor, full-text search, wikilink navigation/backlinks.
  Integrations are frozen; exports, updater and extra packaging are post-v1.

## Non-goals for v1

Mobile, real-time collaboration/CRDT, a plugin runtime (reserve the boundary only), a web
version, telemetry, and bundled cloud storage.
