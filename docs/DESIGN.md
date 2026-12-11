# sic — design

<!-- impeccable:design-schema 1 -->

**World:** a code editor's chrome, Zed's language. Panels are flat solid fills cut by
1px hairlines; nothing is rounded; the text is the only decoration. The single accent
marks state (focus, unsaved, today, links) and never fills a surface at full strength.

**Mode:** Operate. Familiar editor conventions beat invention; density and keyboard
reachability are the craft.

## Tokens

Implemented in `app-ui/src/theme.rs`; values are the dark theme.

| Role | Value | Used for |
|---|---|---|
| content | `#24272e` | editor, active tab, content pane |
| chrome | `#15171b` | status bar, title bar, window frame |
| sidebar | `#1b1e24` | sidebar, top bar, tab strip, pane headers |
| popover | `#2e3139` | command palette, modal forms, menus |
| hairline | `#3d414a` | every border and divider |
| hover | `#2b2e35` | row and control hover |
| active | `#363a43` | selected row, active toggle |
| text | `#e4e6ec` | primary text |
| muted | `#a6acb8` | secondary text, metadata, hints |
| accent | `#5b9dff` | focus ring, caret, today, unsaved dot |
| danger | `#f07178` | errors and conflicts |

The dark theme is a layered gray, not near-black: content, sidebar and chrome each
get their own step so panels read as separate surfaces and hairlines stay visible.
Light mode mirrors the roles (`#fcfcfd` content, `#f2f2f4` chrome, `#d9dbe0` hairline,
accent `#2b63d9`). Radius is `0` for every control, `radius_lg` included; shadows are
off; surfaces stay solid. The View menu's checkable **Dark theme** row switches modes
at runtime and writes `theme` back to `settings.json`; the app does not follow the OS
appearance.

## Type

- One font: Lilex (OFL-1.1) for the UI and the editor, bundled so the app does not
  depend on system fonts. Editor 14px.
- UI sizes stay on the existing rem scale: 14px rows and controls, 12px metadata and
  status. No display sizes inside the app.
- Tab and panel titles are sentence case.

## Structure

- Top bar 34px across the whole window: the File/View/Settings menus at the left, the
  vault name muted at the right, and, when a vault is open, a `Search` + **Go to note**
  control that opens the quick switcher centred in the window (the side regions take
  equal width so it stays on the window's midline). There is no `sic` wordmark; the
  window title carries the app name.
- A 34px vertical rail runs down the window edge on the sidebar's outer side (it
  follows the sidebar when View moves it to the right): the five pane options (Notes,
  Tasks, Calendar, Projects, Links) as 34px square cells at the top, then a hairline and
  New note and New folder pinned to the bottom. The active option is filled, the others
  take a hover fill, and every cell has a tooltip naming the pane and what it holds. The
  rail shares the sidebar fill and is cut from the pane body by a hairline.
- Notes, Tasks, Projects and Links are lenses: selecting one may load data and move
  focus, but it never replaces the open note or closes the calendar/project surface. The
  Calendar rail cell is the one destination: it opens the calendar tab and leaves the
  note in its tab. Content otherwise changes only from an explicit open or close action.
  When a dashboard is open, selecting Notes focuses the tree; Escape from a lens returns
  to Notes without closing the surface, and the surface's close control, its tab close or
  `ctrl-shift-c` closes the calendar.
- Sidebar 248px by default, resized by dragging the edge between pane and content
  (clamped to 160–480px, double-click the edge to reset), holding a flush 26px-row
  list. Notes is a folder tree, folders before notes at every level, 12px of indent
  per level, a chevron that folds a folder (the folded set persists in the workspace
  state) and the Markdown suffix hidden. A note row is its name only; folders and notes
  share one text column so the eye scans one edge. A project folder carries a small
  muted square marker after its name. Tasks and Projects pin one primary action at the
  bottom of the list (Capture task, New project); the Calendar Day list has none.
  Right-click a note for Open / Open in new tab / Rename / Reveal / Move to trash, a
  folder for Open project (when marked) / New note / New folder / Use as project /
  Rename / Reveal / Move to trash, and the empty list for the two create actions; the
  File menu repeats them for keyboard users. Moving to trash renames the entry into
  `.trash/` in the vault and closes its
  tabs; a dirty buffer refuses it. The View menu can hide the sidebar or move it to
  the right edge; the choice persists. The status bar counts the active pane; the
  rail's filled cell marks which one.
- Tasks is one pane with a 26px **By project** / **By due** header. By project is the
  inventory: every task grouped by project folder, closed rows muted. By due is the plan:
  open tasks in Overdue / Today / Tomorrow / each date / No due date. The header stays
  visible in the empty and error states; By due's empty state offers **Show all tasks**
  when closed tasks exist. The grouping persists in `.sic/workspace.json`.
- Calendar: a 34px header with previous/title/next, Today, a category filter when the
  loaded events define categories, New event, Month/Week and close; the grid fills the
  pane. The sidebar's Calendar pane is the Day list: open tasks due the selected day,
  then all-day events, then timed events by time. Event rows show their categories as
  muted text beside the title. A task marker toggles in place and stops the row click;
  the row opens the source note; an event row opens the editor. The day header
  counts open tasks and events, and "Nothing on this day" appears only when both are
  empty. The month grid marks a day with open due tasks with a 4px accent square. The
  empty calendar says No events yet and offers New event; saving creates `calendar/`.
- Note tabs: one 34px strip above the content, flush left, with the close control
  revealed when a tab is hovered, an overflow menu, a New note `+`, and the
  Live/Source/Reading mode cell at the end. The active tab uses the content fill; the strip shares the sidebar
  fill. An unsaved tab carries a round accent dot; duplicate basenames show the last
  directory and file name, or the full path when those collide. There is no second
  header row under the tabs. The open calendar or project is the last tab, named
  Calendar or the project title: it stays in the strip while a note is active, clicking
  it returns to that surface, and its close control closes the view.
- Editor: the buffer starts directly under the tab strip and uses the full width;
  the reading view reads in a 760px column centred in the pane so long lines stay
  readable. Live Preview renders Markdown as the buffer changes and reveals the
  caret's construct as source; Source shows the same buffer plain; the mode is per
  tab and the reading view returns to whichever editing mode was active.
- Garden: a dashboard tab with one horizontal bed per folder, a muted 12px folder
  label and a 1px ground line. One plant per note, drawn in code: the stem scales with
  note length, leaves count incoming references (at most 12), and the colour fades from
  success green to muted gray over 30 days without an edit. Hover or keyboard focus
  draws accent roots to every connected plant in any bed and dims the rest; click or
  Enter opens the note. The status bar carries the name, reference count and last edit.
  The content scrolls vertically and uses only theme colours and 1px lines.
- Project page: a 34px header that wraps when narrow, with back, the folder-name title
  (opens the project note), the muted folder path, New note, New task and close; then one
  repository row with a muted status line, the declared path and an **Open** action, the
  project's open tasks in the Tasks row style, and a muted closed-task count. Closed
  tasks are not rows and there is no notes list: the tree is the index. Escape returns to
  the previous note; back returns to the project list. There is no status, board,
  timeline, milestones or owners surface.
- Toolbars, pane headers and the top bar share the sidebar fill; the status bar uses the
  darker chrome fill. Both are cut by a hairline. The status bar is one 26px line of
  12px metadata carrying the active pane's count and the note's word and character
  counts on the left, and the caret's line/column plus zoom on the right, each fact a
  cell cut by a full-height hairline. The View menu can hide it.
- Overlays (menus, palette, event form) are square, bordered, and sit above a dimmed
  backdrop. The command palette lists notes, search, capture, every pane, Tasks by due,
  both task groupings, New calendar event, ICS and quit. The event form has categories
  and a grouped Link select; both show their values as one line. A recurring event's
  editor shows a muted "Series · only the stored occurrence is shown" line. List rows,
  tabs and calendar entries carry a right-click menu with the same actions as their
  keyboard and click paths.
- Empty content states carry their next step: no vault points at settings, no note
  offers New note and Go to note, an empty calendar offers New event. A first run with
  no vault and no vault-open error shows the vault state alone at the window centre:
  the rail and sidebar stay hidden until a vault opens. A vault-open error keeps the
  sidebar so its message stays visible.
- The window has a 640×480 minimum; calendar and project headers wrap to a second row
  instead of clipping when the content pane is narrow.

## Rules

- No rounded corners, no pills, no gradients, no blur. A control is a rectangle.
- One accent. Never tint a whole panel or a row with it; use it on the caret, focus,
  today, unsaved and links.
- A seam between two components is a 1px hairline that snaps to the shared edge and
  runs its full height. Inline prose and list metadata use `·`; never a `|` glyph.
- Selection is a solid neutral fill, not a blue block and never a side stripe.
- Action results use one notice: muted for a confirmation or status, danger for a
  refusal or failure; a success never reads as an error. Notes-pane results are a square
  bottom-right toast on the popover fill, with a hairline border and 12px text. A
  confirmation leaves after four seconds and drains a 2px bar for its remaining time; a
  refusal stays until the next action and has no bar. Prompt footers keep the inline
  form.
- Lists are contiguous rows, 26px high, one line per item, truncated rather than
  wrapped. Rows carry no gaps.
- Icons come from the Lucide set `gpui-component` bundles (plus the app's own
  `icons/list-todo.svg` and `icons/folder-plus.svg`) at 14px; no Unicode glyphs as
  icons.
- Keyboard first, but quiet: shortcuts stay in the keymap and every action is reachable
  from a menu or click path; no surface prints shortcut text or a hint line.
- A surface header may wrap; it never clips. Narrow panes drop no action.
