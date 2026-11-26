# D-0015: Task view reads a throwaway index

- Status: accepted
- Date: 2026-11-25
- Task: M3-002

## Context

M3-001 added `Index::tasks`, but `app-ui` still reads only the vault. The M3 task view
needs parsed tasks without duplicating the parser in the UI. The CLI owns a persistent
index at `AppPaths::index_path(vault)`, while the app has no index-path plumbing, watcher
or write coordination. The view is read-only, so stale rows cannot lose user data.

## Decision

When the Tasks pane is shown, `app-ui` builds an in-memory `Index` on the background
executor, rebuilds it from the open vault and queries all tasks. Opening the pane again,
a successful save while it is visible, and the `Reload notes` command replace the pane
with a fresh query. Results are sorted in the view: open tasks first, then cancelled and
done, each by due date (undated last), note path and source order. No index file or note
is written by the view.

## Consequences

Startup and normal note editing do not pay for task indexing; opening the pane reads the
whole vault once and shows a loading state. The UI and CLI indexes are independent, so
external edits appear only when the pane is reopened or the save path refreshes it.
Shortcut: the pane does a full in-memory rebuild per open; upgrade when a vault read is
slow enough to notice or live task updates are needed, then share the persistent index
and watcher with `app-runtime`.
