# D-0049: The rail carries the sidebar toggle and the create actions again

- Status: accepted (requested by the user, 2026-12-13)
- Date: 2026-12-13
- Task: M16-002
- Amends: D-0045 (rail = five cells)

## Context

M15-009 cut the rail to five view cells and moved New note and New folder to the palette,
the File menu and `ctrl-shift-n`, and gave the sidebar toggle to the Notes cell. In use
the rail is where a pointer user reaches create and hide: the File menu is two clicks
behind a hidden top-bar strip, and a Notes cell that hides the tree gave a view cell a
second job.

## Decision

- The rail is two groups. Top: five view cells, Home, Notes, Tasks, Calendar, Projects.
  Bottom, pinned behind hairlines: **Hide/Show sidebar**, **New note**, **New folder**.
- One action per cell. Notes reveals the tree and focuses it (it never hides it); the
  bottom toggle hides and shows the sidebar. Only the five view cells report a selected
  state; the bottom three are actions.
- Every cell has a tooltip in the form `Name - description`.
- The view headers lose their own Close cell (Calendar, project hub): the tab's close
  control is the one way to close a view. The hub offers Remove project only for a
  missing folder; the Projects row menu and the palette keep it for the rest.

## Consequences

- DESIGN "Structure" and PRODUCT describe the rail as five view cells plus a bottom group.
- The palette, File menu and `ctrl-shift-n` still create notes and folders.
