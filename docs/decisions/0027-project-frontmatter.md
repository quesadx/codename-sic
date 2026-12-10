# D-0027: Project frontmatter schema

- Status: superseded by D-0036
- Date: 2026-11-25
- Task: M5-001

## Context

Stack §7 defines a project as a Markdown note with frontmatter (status, milestones,
linked repos, owners) and keeps projects readable and diffable. `app-core` already
preserves unknown frontmatter keys and indexes every key/value pair, and tasks already
carry `project:` metadata. M5 needed one detection rule and one field shape that the
views, the index lookup and later git/forge tasks can share.

## Decision

- A project is a note whose frontmatter has `type: project`, compared trimmed and ASCII
  case-insensitively. No tag, filename or folder convention participates.
- `app-projects::parse` reads the note through `app-core::note`, so title fallback, YAML
  errors and heading extraction match the rest of the app. Fields:
  - `title`: frontmatter `title`, else the first heading, else the file stem.
  - `status`: trimmed and lowercased; missing or empty means `active`. Any string is
    accepted; `active`, `paused` and `done` are the documented values, and views sort
    unknown values after them.
  - `owners` and `repos`: a string or a list of strings; values are trimmed, empty ones
    dropped, and `repos` is kept verbatim for M5-003 to resolve.
  - `milestones`: a list whose entries are either a name string or a mapping with
    `name` (required), `due` (optional `YYYY-MM-DD` civil date) and `done` (optional
    bool, default false). A malformed entry is an error naming its 1-based position.
  - Unknown keys are ignored and never rewritten.
- Project data is not copied into a new SQLite table. `app-core::Index` gains a generic
  `notes_with_frontmatter(key, value)` query that compares scalar string values, and
  `app-projects::load` re-reads only those notes from the vault. The files remain the
  source of truth and the index stays disposable.
- Parse failures are per file (`ProjectList::errors`) so one bad project cannot hide the
  others.

## Consequences

The app never rewrites frontmatter to create or normalize a project, so there is no
migration and no data-loss path. The `type: project` marker and field names are now a
user-facing contract; renaming them needs a compatibility path. Listing projects costs
one frontmatter query plus one read per project note, which suits a handful of projects;
if projects grow into the thousands, add a project table derived during indexing.
Milestone dates use `jiff` civil dates and the same ISO format as tasks and the CLI.
