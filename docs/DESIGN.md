# ksic — design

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
- UI text has two sizes: 14px controls and body, 12px metadata and status. Every
  button label uses the 14px control size; metadata, section labels and the status bar
  are the only roles that step down. No display sizes and no bold in the UI chrome;
  hierarchy comes from colour and position, never from weight. Markdown content keeps
  its own emphasis.
- Section labels (project sections, Tasks group headers) use the 12px metadata size, so
  they read as headings while staying quieter than a row title. Task-list markers are
  12px muted: state, not title text.
- Reading headings follow the Live editor's 1.8 / 1.5 / 1.3 / 1.15 scale, so toggling
  modes never resizes a heading.
- The reading view sets 1.5 line height and a 1rem paragraph gap; the editor keeps its
  tighter leading. Project and calendar page titles take the 14px control size in the
  primary text colour, so they lead without stepping up a size.
- Tab and panel titles are sentence case.

## Size scale

Every dimension comes from `app-ui/src/scale.rs`; no surface invents a size. Lengths are
rem at the 16px base, on a 4px rhythm (4, 8, 12, 16, 20, 24, 32, 40, 48, 64, 72, 128),
so zoom scales the whole app.

- `ROW` 24px: list rows, menu rows, the status bar and small text toggles.
- `BAR` 32px: top bar, rail width and cells, tab strip, calendar and project headers.
- `ICON` 14px beside control text, `ICON_SM` 12px beside metadata.
- `MARK` 4px: accent squares, the unsaved dot and the notice time bar.
- Hairlines are one physical pixel, never a rem.
- Panel measures stay on the same rhythm: sidebar 248px (160-480), menus 240px, dialogs
  512px, palette 600px, toast 320px, readable column 672px.

## Structure

- Top bar 32px across the whole window: a 32px trigger carries the three-line
  Lucide `Menu` icon flush at the left, centred on the rail's icon column. Opening it
  slides File, View and Settings out from behind the trigger as one quiet row: no
  dividers, the same 12px leading inset and an even gap between labels, each the full
  bar height. The trigger turns into an X while the strip is out, and the open menu
  takes the active fill. The strip is an overlay, so the vault name at the right (12px
  from the edge) and, when a vault is open, the `Search` + **Go to note** control that
  opens the quick switcher stay put: the side regions take equal width to keep the
  control on the window's midline. The bar's bottom hairline paints over the labels, so
  the seam runs unbroken from edge to edge. There is no `ksic` wordmark in the
  working chrome; the window title carries the app name.
- A 32px vertical rail runs down the window edge on the sidebar's outer side (it
  follows the sidebar when View moves it to the right): the six pane options (Notes,
  Tasks, Calendar, Projects, Links, Garden) as 32px square cells at the top, then a
  hairline, the Hide/Show sidebar cell, a hairline, and New note and New folder pinned
  to the bottom. The active option is filled, the others take a hover fill, and every
  cell has a tooltip naming the pane and what it holds. The rail stays when the sidebar
  hides, so its toggle, a pane cell or the View menu brings the sidebar back. The rail
  shares the sidebar fill and is cut from the pane body by a hairline.
- Everything in the main area is a tab (D-0045): a note is one tab per file, Calendar
  and Garden are one tab each, and a project page is one tab per project folder.
  Opening what is already open selects its tab, and the strip keeps the order tabs were
  opened in; the open tabs, their order and the selected tab persist in
  `.ksic/workspace.json`. The sidebar panes (Notes, Tasks, Projects, Links) only choose
  what the sidebar lists: selecting one may load data and move focus, but it never
  changes the selected tab. The Calendar and Garden rail cells and a project row open or
  select their tab and leave the others in the strip. A tab's close control, `ctrl-w` or
  (Calendar) `ctrl-shift-c` closes it, and the main area returns to the note you were
  in, else the nearest tab. When a view is selected, choosing Notes focuses the tree and
  Escape from a pane returns to Notes without closing the view.
- Sidebar 248px by default, resized by dragging the edge between pane and content
  (clamped to 160–480px, double-click the edge to reset), holding a flush 24px-row
  list. Notes is a folder tree, folders before notes at every level, 12px of indent
  per level, a chevron that folds a folder (the folded set persists in the workspace
  state) and the Markdown suffix hidden. A note row is its name only; folders and notes
  share one text column so the eye scans one edge. A project folder carries one muted
  14px mark after its name: the GitHub or GitLab brand for a repository hosted there,
  a git branch for another or remote-less repository, and a folder for a project with
  no repository linked yet. The `_project.md` marker is plumbing, not a tree row: the
  project page title opens it. A project row in the Projects pane shows its open task
  count at the trailing edge when it has any, and the folder path only when titles
  collide. Tasks and Projects pin one primary action at the
  bottom of the list (Capture task, New project); the Calendar Day list has none.
  Right-click a note for Open / Open in new tab / Rename / Reveal / Move to trash, a
  folder for Open project (when marked) / New note / New folder / Use as project /
  Rename / Reveal / Move to trash, and the empty list for the two create actions; the
  File menu repeats them for keyboard users. Moving to trash renames the entry into
  `.trash/` in the vault and closes its
  tabs; a dirty buffer refuses it. The rail's Hide/Show cell or the View menu hides
  the sidebar, which can also move to the right edge; the choice persists. The status
  bar counts the active pane; the rail's filled cell marks which one.
- Tasks is one pane with a 24px **By project** / **By due** header. By project is the
  inventory: every task grouped by project folder, closed rows muted. By due is the plan:
  open tasks in Overdue / Today / Tomorrow / each date / No due date. The header stays
  visible in the empty and error states; By due's empty state offers **Show all tasks**
  when closed tasks exist. The grouping persists in `.ksic/workspace.json`.
- Calendar: a 32px header with previous/title/next, Today, a category filter when the
  loaded events define categories, New event, Month/Week and close; the grid fills the
  pane. The sidebar's Calendar pane is the Day list: open tasks due the selected day,
  then all-day events, then timed events by time. Event rows show their categories as
  muted text beside the title. A task marker toggles in place and stops the row click;
  the row opens the source note; an event row opens the editor. The day header
  counts open tasks and events, and "Nothing on this day" appears only when both are
  empty. The month grid marks a day with open due tasks with a 4px accent square. The
  empty calendar says No events yet and offers New event; saving creates `calendar/`.
- Note tabs: one 32px strip above the content, flush left, with the close control
  revealed when a tab is hovered, an overflow menu, and the Live/Source/Reading mode
  cell at the end. The active tab uses the content fill; the strip shares the sidebar
  fill. An unsaved tab carries a round accent dot; duplicate basenames show the last
  directory and file name, or the full path when those collide. There is no second
  header row under the tabs. The open calendar or project is the last tab, named
  Calendar or the project title: it stays in the strip while a note is active, clicking
  it returns to that surface, and its close control closes the view.
- Editor: the buffer starts directly under the tab strip. Readable line width (View
  menu, on by default) centers note text in a 672px column with side padding; with it
  off the buffer uses the full pane width. The reading view shares the same measure,
  so long lines stay readable. Live Preview renders Markdown as the buffer changes and
  reveals the caret's construct as source (formatting markers included); Source shows
  the same buffer plain; the mode is per tab and the reading view returns to whichever
  editing mode was active.
- Garden: a dashboard tab with one horizontal bed per folder, a muted 12px
  `folder - count` label and a 1px ground line. One plant per note, drawn in code with
  its name on a 12px marker under the ground; beds with few notes spread their plants
  across the pane, crowded beds wrap. The stem scales with note length on a log curve,
  leaves count incoming references (at most 12), and the colour fades from success green
  to muted gray over 30 days without an edit. The garden opens undimmed; hover, or the
  first arrow key, draws accent roots under the nameplates to every connected plant,
  marks the selection with a 4px accent square and dims the rest. Left/right move within
  a row and up/down between rows, scrolling the selection into view; a click on a plant
  or its name, or Enter, opens the note. The status bar carries the name, reference
  count and last edit, and the empty garden offers New note. The content scrolls
  vertically and uses only theme colours and 1px lines.
- Project page: a 32px header that wraps when narrow, with back, the folder-name title
  (opens the project note), the muted folder path when it adds a parent (a top-level
  project repeats its title and omits it), New note, New task, New event and close; the
  header takes the content fill so it joins the project tab, as the calendar does. Under
  it, one repository line: a branch mark, the declared path and an **Open** action, or a
  single **Link repository** action when none is linked. Then the project's open tasks
  under a `Tasks - n open` heading in the Tasks group-header style, the closed-task count
  trailing on that same line, and the linked upcoming events under an Events heading when
  any exist; an empty Events section is omitted instead of holding an empty line. Closed
  tasks are not rows and there is no notes list: the tree is the index. Escape returns to
  the previous note; back returns to the project list. There is no status, board,
  timeline, milestones or owners surface.
- Toolbars, pane headers and the top bar share the sidebar fill, except the calendar and
  project headers, which take the content fill so they join their dashboard tabs; the
  status bar uses the darker chrome fill. Both are cut by a hairline. The status bar is one 24px line of
  12px metadata carrying the active pane's count and the note's word count on the left,
  and the note's character count, the caret's line/column and zoom on the right, each
  fact a cell cut by a full-height hairline. The View menu can hide it.
- Overlays (menus, palette, event form) are square, bordered, and sit above a dimmed
  backdrop. The command palette lists notes, search, capture, every pane, Tasks by due,
  both task groupings, New calendar event, ICS and quit. The event form has categories
  and a grouped Link select; both show their values as one line. A recurring event's
  editor shows a muted "Series - only the stored occurrence is shown" line; a short
  window scrolls the form's fields while Save and Cancel stay in view. List rows, tabs
  and calendar entries carry a right-click menu with the same actions as their keyboard
  and click paths.
- Empty content states carry their next step: no note offers New note and Go to note, an
  empty calendar offers New event. The state line takes the primary text colour and its
  hint the muted one, so the state reads before the instruction. A first run with no
  vault and no vault-open error opens a separate 720×600 setup window instead of the
  shell. A 248px brand panel in the popover fill holds the original ksic logo at
  128px at its top, the lowercase `ksic` wordmark and *A local-first workspace*, and
  one muted line at its foot: no account, no telemetry. The content pane starts on
  the brand panel's top line with one 14px title, one 14px sentence on what a vault
  is, then one form: Vault name, the location field at the home directory with
  Change… inside it, and one action row at the trailing edge — **Open folder…**
  (ghost, the platform picker for an existing folder) beside the primary **Create
  vault**. An inline refusal sits under the action row. The config folder is one
  quiet link at the column's foot, on the panel's foot line.
  Choosing or creating a folder saves it to settings, opens the 1200×800 workspace
  window and closes setup, so the shell is built only once there is something to show.
  A vault-open error from settings keeps the shell and its sidebar message.
- The workspace window has a 640×480 minimum. The setup window opens at 720×600 as a
  dialog, resizes down to 560×480, and keeps its form in a centred 480px column: a
  window manager that gives it more room adds background rather than wider fields.
  Calendar and project headers wrap to a second row instead of clipping when the
  content pane is narrow.

## Motion

One figure, 150 ms on the kit dropdown's ease-out curve. The top bar's menu strip
slides out from behind its trigger and the trigger's icon fades into a close mark;
floating surfaces (top-bar menus, the command palette, the event form) fade in while
settling 0.5 rem from above, and a backdrop fades with its panel. Opening a folder in
the Notes tree drops its rows in from the same 0.5 rem; folding is instant. A notice
settles 0.5 rem down into the bottom corner; its time bar drains linearly over the four
seconds it is readable. The sidebar is the one panel that resizes: it gives its
width to the content and takes it back on the same curve, with the rail staying put.
Everything else is instant: panes, tabs, dialogs and every other dismissal never
animate, because the editor must answer the next keystroke, not the last click. The
figure lives in `app-ui/src/shell/motion.rs` and every transition calls it; there are
no loops and no hover motion, and GPUI renders the settled frame when the platform
asks for reduced motion.

## Rules

- No rounded corners, no pills, no gradients, no blur. A control is a rectangle.
- One accent. Never tint a whole panel or a row with it; use it on the caret, focus,
  today, unsaved and links.
- A seam between two components is a 1px hairline that snaps to the shared edge and
  runs its full height. Inline prose and list metadata use ` - `; never a `|` glyph.
- Selection is a solid neutral fill, not a blue block and never a side stripe.
- Action results use one notice: muted for a confirmation or status, danger for a
  refusal or failure; a success never reads as an error. Notes-pane results are a square
  bottom-right toast on the popover fill, with a hairline border and 12px text. A
  confirmation leaves after four seconds and drains a 4px bar for its remaining time; a
  refusal stays until the next action and has no bar. Prompt footers keep the inline
  form.
- Lists are contiguous rows, 24px high, one line per item, truncated rather than
  wrapped. Rows carry no gaps.
- Icons come from the Lucide set `gpui-component` bundles (plus the app's own
  `icons/list-todo.svg` and `icons/folder-plus.svg`) at 14px; no Unicode glyphs as
  icons.
- Keyboard first, but quiet: shortcuts stay in the keymap and every action is reachable
  from a menu or click path; no surface prints shortcut text or a hint line.
- A surface header may wrap; it never clips. Narrow panes drop no action.
