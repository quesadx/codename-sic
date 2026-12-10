# Release note — folder projects, grouped tasks and due dates

This release rebuilds projects as vault folders and removes the mini issue tracker that
could not create or edit work.

## Projects are folders now

A folder containing `_project.md` is a project. The folder name is the title, every note
under it belongs to the project, and the folder path is the identity, so renaming or
moving the folder keeps its notes and tasks attached. The folder context menu and the
palette can turn an existing folder into a project without moving files.

The project page shows one optional repository, the folder's tasks and its notes, with
New note and New task actions. The repository is linked with the native folder picker;
only a folder that resolves to a git repository is accepted and only the quoted `repo:`
key in `_project.md` is written. Branch, change counts, ahead/behind and the last commit
come from a read-only `git2` snapshot.

## Tasks

- The Tasks pane groups by project folder, with **No project** last, open tasks first
  and closed tasks dimmed. Rows name their source note; `Inbox.md` is omitted.
- `ctrl-n` captures into the open project's `Inbox.md`, the active note's project inbox,
  or the vault `Inbox.md`; the prompt names the target.
- `d` sets a task's due date and `shift-d` clears it. Only the `📅` token and its
  surrounding space change; the rest of the line stays byte-identical.
- The status bar counts open tasks.

## Removed

Board, timeline, milestones, owners, project status, GitHub/GitLab follow-ups, the
follow-up refresh command, the `Forge`/`octocrab` path and the GitHub keyring secret are
removed. Task `project:`, `repo:` and `follow-up:` tokens no longer group, display or
resolve; they are still stripped from titles so old lines show clean text. Move the
notes into a project folder to group their tasks.

## Legacy projects

Existing `type: project` notes outside a project folder still open as legacy single-note
projects: title, first `repos:` entry and its tasks, with a banner. Folder projects win
inside their folder. Move a legacy note into its own folder to adopt the folder model.

## Workspace

Open tabs, the active note and folded folders now live in `<vault>/.sic/workspace.json`,
a small diffable file that travels with the vault. A missing note is skipped and a
malformed file falls back to an empty workspace; `.sic/` stays out of the tree and index.
