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
  follows the sidebar when View moves it to the right): the six pane options (Notes,
  Tasks, Agenda, Calendar, Projects, Links) as 34px square cells at the top, then a
  hairline and New note and New folder pinned to the bottom. The active option is
  filled, the others take a hover fill, and every cell has a tooltip naming the pane
  and what it holds. The rail shares the sidebar fill and is cut from the pane body by
  a hairline.
- Sidebar 248px by default, resized by dragging the edge between pane and content
  (clamped to 160–480px, double-click the edge to reset), holding a flush 26px-row
  list. Notes is a folder tree, folders before notes at every level, 12px of indent
  per level, a chevron that folds a folder (the folded set persists in the state
  directory) and the Markdown suffix hidden. A note row is its name only; folders and
  notes share one text column so the eye scans one edge. Tasks, Projects and Calendar
  pin one primary action at the bottom of the list (Capture task, New project, New
  event). Right-click a note for Open / Open in new tab / Rename / Reveal / Move to
  trash, a folder for New note / New folder / Rename / Reveal / Move to trash, and the
  empty list for the two create actions; the File menu repeats them for keyboard
  users. Moving to trash renames the entry into `.trash/` in the vault and closes its
  tabs; a dirty buffer refuses it. The View menu can hide the sidebar or move it to
  the right edge; the choice persists. The status bar counts the active pane; the
  rail's filled cell marks which one.
- Calendar: a 34px header with previous/title/next, Today, New event, Month/Week and
  close; the grid fills the pane. The sidebar's Calendar pane lists the selected day's
  events (time column, title) with a pinned New event action, so a day selection has a
  readable result and a way to add to it. The empty calendar says No events yet and
  offers New event; saving creates `calendar/`.
- Note tabs: one 34px strip above the content, flush left, with the close control
  revealed when a tab is hovered, an overflow menu, a New note `+`, and the Raw/Preview
  cell at the end. The active tab uses the content fill; the strip shares the sidebar
  fill. An unsaved tab carries a round accent dot; duplicate basenames show the last
  directory and file name, or the full path when those collide. There is no second
  header row under the tabs. The open calendar or project is the last tab, named
  Calendar or the project title: it stays in the strip while a note is active, clicking
  it returns to that surface, and its close control closes the view. Agenda opens the
  calendar surface beside the task agenda, since both are read by date.
- Editor: the buffer starts directly under the tab strip and uses the full width;
  preview reads in a 760px column centred in the pane so long lines stay readable.
  The buffer is highlighted with syntect: headings, emphasis, code, links and lists
  take the theme's syntax colours, while the caret and selection keep the one accent.
- Project page: a 34px header that wraps when narrow, with back, the folder-name title,
  the muted folder path, New note, New task and close; then one repository row, the
  project's tasks and its notes, each with a one-line empty state. Escape returns to the
  previous note; back returns to the project list. There is no status, board, timeline,
  milestones or owners surface.
- Toolbars, pane headers and the top bar share the sidebar fill; the status bar uses the
  darker chrome fill. Both are cut by a hairline. The status bar is one 26px line of
  12px metadata carrying the active pane's count and the note's word and character
  counts on the left, and the caret's line/column plus zoom on the right, each fact a
  cell cut by a full-height hairline. The View menu can hide it.
- Overlays (menus, palette, event form) are square, bordered, and sit above a dimmed
  backdrop. The command palette lists notes, search, capture, every pane, New calendar
  event, ICS and quit. List rows, tabs and calendar entries carry a right-click menu
  with the same actions as their keyboard and click paths.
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
