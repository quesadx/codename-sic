# D-0036: Projects are folders

- Status: accepted
- Date: 2026-12-10
- Task: M10-001
- Supersedes: D-0027

## Context

D-0027 made a project a note with `type: project` frontmatter (status, owners,
`repos:` and milestones). Tasks attached to it through a hand-typed `project:` token,
so the link was invisible in the files, broke on rename, and could not express a
project named with two words. The page could not create a note, a task or a repo link,
and the board, timeline and follow-up layer had no way to be edited. M10 replaces that
mini issue tracker with the workspace model the product actually needs.

## Decision

- A project is a vault folder containing `_project.md`. The exact filename is the
  marker; the folder path is the identity and the folder name is the title. Renaming or
  moving the folder keeps its notes and tasks attached.
- `_project.md` is a normal note. Its only reserved frontmatter key is an optional
  `repo:` string. `type`, `title`, `status`, `owners`, `repos` and `milestones` are not
  a project contract; unknown keys are ignored and never rewritten.
- Every indexed `.md` under the project folder is a project note, including the marker.
  The vault walk already skips hidden folders and `.trash/`; the marker's folder can be
  the vault root, in which case every note belongs to it.
- Projects do not nest. A marker below another project is reported as a nested-marker
  error, ignored as a project, and its files stay with the nearest ancestor project.
- One repository per project. A second repository is another project; a `repos:` list
  can return if a real need appears.
- Existing `type: project` notes outside a project folder remain readable as legacy
  single-note projects: the title comes from the note, the repo from the first `repos:`
  entry, and the tasks are the note's checkboxes. A folder project wins over a legacy
  note inside it.
- Discovery uses the existing index: `note_paths()` for markers and notes, and
  `notes_with_frontmatter("type", "project")` for legacy notes. No project table and no
  directory walk are added.
- `app_projects::create` creates the folder chain and a `# <folder name>` marker in
  place. It moves no files and refuses an existing marker, a folder below a project, and
  an invalid name.

## Consequences

The folder tree is now the project list, so there is nothing to keep in sync: a project
exists while its folder exists, and moving a note in or out changes its membership.
Old `project:` tags stop grouping tasks; the files are not rewritten and the parser
still strips the token from titles. Old project pages lose status, owners, milestones,
the board and the timeline; those are M10-002/M10-004. The legacy note path stays until
real vaults can move their notes into folders; a converter is not part of this release.
