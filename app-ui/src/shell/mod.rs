//! The application shell: sidebar, note list, content pane and status bar.
//!
//! Note bodies are read from the filesystem in the background so a large or slow
//! file never blocks the UI thread. Full-text search reads the persistent SQLite
//! index in the background; the notes themselves remain the source of truth.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use crate::calendar_view::{self, CALENDAR_DIR, CalendarData};
pub(super) use crate::scale;
use app_calendar::{
    CalendarFile, CalendarStore, EventFields, EventTime, StoreError, StoredCalendar, export_file,
    import_file,
};
use app_core::index::{Index, Resolver, SearchHit, TaskQuery, TaskRecord};
use app_core::task::TaskStatus;
use app_core::vault::{NoteContent, Vault, VaultError};
use app_projects::{self, FolderProject, ProjectFileError, ProjectList};
use app_runtime::workspace::{TaskGrouping, Workspace};
use app_runtime::{AppPaths, Keymap};
use gpui_kit::base::{
    HandleEdge, InteractiveElementExt as _, Selectable, VirtualListScrollHandle, resize_handle,
    v_virtual_list,
};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::dialog::{DialogEntrance, DialogFooter, DialogTitle};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::component::searchable_list::{SearchableGroup, SearchableVec};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::text::{TextView, TextViewState, TextViewStyle};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Sizable, WindowExt as _, status_bar::StatusBar,
};
use gpui_kit::{
    Action, Animation, AnimationExt as _, AnyElement, App, AppContext, Axis, ClickEvent, Context,
    DragMoveEvent, Entity, FocusHandle, Focusable, Hsla, IntoElement, KeyBinding, KeyDownEvent,
    Keystroke, ParentElement, Pixels, Render, Role, ScrollHandle, SharedString, Size, Styled,
    Subscription, TestSupportExt, WeakEntity, Window, div, point, prelude::*, px, relative, rems,
    size,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use zorite_editor::{EditorEvent, EditorState};

gpui_kit::actions!(palette, [DismissPalette, OpenCommands, OpenNotes, Quit]);
gpui_kit::actions!(search, [OpenSearch]);
gpui_kit::actions!(vault, [ReloadNotes]);
gpui_kit::actions!(view, [ShowNotes, ZoomIn, ZoomOut, ZoomReset]);
gpui_kit::actions!(
    note,
    [
        NewNote,
        SaveNote,
        TogglePreview,
        ToggleSource,
        OpenLink,
        OpenInNewTab,
        CloseTab,
        NextTab,
        PreviousTab
    ]
);
gpui_kit::actions!(tasks, [ToggleTasks, ToggleAgenda, QuickCapture]);
gpui_kit::actions!(projects, [ToggleProjects]);
gpui_kit::actions!(calendar, [ToggleCalendar]);

/// Shown when a task toggle would race an unsaved buffer in its note.
const UNSAVED_TASK_TOGGLE: &str = "Unsaved changes: save before toggling tasks.";
/// Shown when capture would race an unsaved buffer in the capture note.
const UNSAVED_CAPTURE: &str = "Unsaved changes: save before capturing.";
/// Shown when changing the vault would leave an unsaved buffer behind.
const UNSAVED_VAULT: &str = "Unsaved changes: save before changing the vault.";
/// Shown when a repository write would race an unsaved project marker.
const UNSAVED_REPO: &str = "Unsaved changes: save before changing the repository.";
const STALE_TASK: &str = "Task changed on disk; tasks refreshed.";
const STALE_CAPTURE: &str = "Inbox changed on disk; try again.";
/// Shown when a due-date write would race an unsaved buffer.
const UNSAVED_DUE: &str = "Unsaved changes: save before changing a due date.";
const DUE_FORMAT: &str = "Use a due date like 2026-12-01.";
const LIVE_MODE: &str = "Live";
const SOURCE_MODE: &str = "Source";
const PREVIEW_MODE: &str = "Reading";
/// The pinned renderer keeps roughly 45 KB per rendered block; past this many
/// non-empty lines a preview can cost hundreds of MB, so the editor stays.
// shortcut: a flat line limit, upgrade when the pinned renderer's per-block cost
// drops or a virtualized preview lands.
const PREVIEW_MAX_LINES: usize = 1_000;
/// Base sizes the zoom level multiplies; keep in step with `theme::init`.
const BASE_FONT_SIZE: f32 = crate::scale::BASE_PX;
const BASE_MONO_SIZE: f32 = crate::scale::BASE_MONO_PX;
/// Sidebar width in rem at first launch, and the bounds a drag clamps to.
const SIDEBAR_WIDTH: f32 = crate::scale::SIDEBAR;
const SIDEBAR_MIN_WIDTH: f32 = crate::scale::SIDEBAR_MIN;
const SIDEBAR_MAX_WIDTH: f32 = crate::scale::SIDEBAR_MAX;
/// Below this width the sidebar's full labels stop fitting.
const SIDEBAR_LABEL_MIN: f32 = crate::scale::SIDEBAR_LABEL_MIN;
/// Below this width a row's trailing fact would leave the title a word or two,
/// so the sidebar drops the fact and the title keeps its text.
const SIDEBAR_METADATA_MIN: f32 = crate::scale::SIDEBAR_METADATA_MIN;

/// The per-folder capture note of a project. The vault's own inbox is the `inbox`
/// setting; this name goes away with per-folder inboxes in M15-005.
const PROJECT_INBOX: &str = "Inbox.md";

/// Fixed command set; label and action travel together so reordering is safe.
/// Navigation comes first: the palette is also how a keyboard user reaches every
/// pane, not only the ten original note actions.
const COMMANDS: [(&str, CommandId); 22] = [
    ("Go to note", CommandId::Notes),
    ("Search notes", CommandId::SearchNotes),
    ("New note", CommandId::NewNote),
    ("New folder", CommandId::NewFolder),
    ("New project", CommandId::NewProject),
    ("Use folder as project", CommandId::UseFolder),
    ("Capture task", CommandId::CaptureTask),
    ("Open inbox", CommandId::OpenInbox),
    ("New calendar event", CommandId::NewEvent),
    ("Go to calendar", CommandId::Calendar),
    ("Go to tasks", CommandId::Tasks),
    ("Tasks by due", CommandId::TasksByDue),
    ("Group tasks by project", CommandId::GroupByProject),
    ("Group tasks by due", CommandId::GroupByDue),
    ("Go to projects", CommandId::Projects),
    ("Open garden", CommandId::Garden),
    ("Open in new tab", CommandId::OpenInNewTab),
    ("Toggle source mode", CommandId::ToggleSource),
    ("Reload notes", CommandId::ReloadNotes),
    ("Import ICS", CommandId::ImportIcs),
    ("Export ICS", CommandId::ExportIcs),
    ("Quit", CommandId::Quit),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommandId {
    Notes,
    Tasks,
    TasksByDue,
    GroupByProject,
    GroupByDue,
    Calendar,
    Projects,
    Garden,
    SearchNotes,
    NewNote,
    NewFolder,
    NewProject,
    UseFolder,
    ProjectNewNote,
    ProjectNewTask,
    LinkRepository,
    ChangeRepository,
    RemoveRepository,
    CaptureTask,
    OpenInbox,
    SetDueDate,
    ClearDueDate,
    NewEvent,
    OpenInNewTab,
    ToggleSource,
    ReloadNotes,
    ImportIcs,
    ExportIcs,
    Quit,
}

const CONFIGURABLE_ACTIONS: [&str; 13] = [
    "palette::OpenNotes",
    "palette::OpenCommands",
    "search::OpenSearch",
    "note::NewNote",
    "note::SaveNote",
    "note::OpenInNewTab",
    "note::ToggleSource",
    "tasks::ToggleTasks",
    "tasks::ToggleAgenda",
    "tasks::QuickCapture",
    "projects::ToggleProjects",
    "calendar::ToggleCalendar",
    "palette::Quit",
];

/// Wait before querying the index, so a fumbled keystroke does not run a search.
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(50);

/// Rows the quick switcher hands to its list. The command list measures every
/// row before its first paint, so handing it a whole 5,000-note vault costs
/// ~340 ms on open and ~190 ms per keystroke. Ranking still sees every note;
/// only the displayed slice is capped.
const PALETTE_ROWS: usize = 100;

/// Hover feedback should read as immediate; the kit's 500 ms default reads as
/// a stall.
const TOOLTIP_SHOW_DELAY: Duration = Duration::from_millis(150);

/// A confirmation toast leaves after this long; its time bar drains over the
/// same span. Refusals stay until the next action, so they get no bar.
const NOTICE_DURATION: Duration = Duration::from_secs(4);

pub fn init(cx: &mut App, keymap: &Keymap) {
    // The editor's own editing keys, scoped to its key context so the app's
    // shortcuts below still win inside a note.
    zorite_editor::bind_keys(cx);
    let mut bindings = vec![
        KeyBinding::new("f5", TogglePreview, None),
        KeyBinding::new("ctrl-enter", OpenLink, None),
        KeyBinding::new("ctrl-shift-enter", OpenInNewTab, None),
        KeyBinding::new("ctrl-w", CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        // Keyboard layouts put "+" behind shift on the same key as "="; keep
        // both spellings so the usual ctrl-+ works without a custom keymap.
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl-shift-=", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        // gpui-component clears a palette query before cancelling. Binding the
        // same context later makes Escape close our overlay on the first press.
        KeyBinding::new("escape", DismissPalette, Some("Command")),
    ];
    bindings.extend(bind_action(
        cx,
        keymap,
        "palette::OpenNotes",
        "ctrl-p",
        OpenNotes,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "palette::OpenCommands",
        "ctrl-shift-p",
        OpenCommands,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "search::OpenSearch",
        "ctrl-shift-f",
        OpenSearch,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::NewNote",
        "ctrl-shift-n",
        NewNote,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::SaveNote",
        "ctrl-s",
        SaveNote,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::OpenInNewTab",
        "ctrl-shift-enter",
        OpenInNewTab,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::ToggleSource",
        "ctrl-shift-m",
        ToggleSource,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "tasks::ToggleTasks",
        "ctrl-t",
        ToggleTasks,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "tasks::ToggleAgenda",
        "ctrl-g",
        ToggleAgenda,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "tasks::QuickCapture",
        "ctrl-n",
        QuickCapture,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "projects::ToggleProjects",
        "ctrl-shift-b",
        ToggleProjects,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "calendar::ToggleCalendar",
        "ctrl-shift-c",
        ToggleCalendar,
    ));
    bindings.extend(bind_action(cx, keymap, "palette::Quit", "ctrl-q", Quit));

    let unknown = keymap
        .bindings
        .keys()
        .filter(|action| !CONFIGURABLE_ACTIONS.contains(&action.as_str()))
        .map(String::as_str)
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        tracing::warn!(
            actions = %unknown.join(", "),
            "ignoring unknown keymap actions; configurable actions: {}",
            CONFIGURABLE_ACTIONS.join(", ")
        );
    }
    cx.bind_keys(bindings);
    gpui_kit::base::TooltipDefaults::new()
        .with_show_delay(TOOLTIP_SHOW_DELAY)
        .install(cx);
}

fn bind_action<A: Action>(
    cx: &App,
    keymap: &Keymap,
    action_id: &str,
    default: &'static str,
    action: A,
) -> Vec<KeyBinding> {
    let Some(keys) = keymap.bindings.get(action_id) else {
        return vec![KeyBinding::new(default, action, None)];
    };
    if keys.is_empty() {
        return Vec::new();
    }

    let mut bindings = Vec::new();
    for key in keys {
        let key = key.trim();
        // Chords are deliberately outside M2-008's scope.
        if key.split_whitespace().count() != 1 {
            tracing::warn!(
                action = action_id,
                keystroke = %key,
                "ignoring keymap entry; expected one keystroke, not a chord"
            );
            continue;
        }
        let known = Keystroke::parse_with_os(key, cx.platform_info().os)
            .is_ok_and(|stroke| is_known_key(&stroke.key));
        if !known {
            tracing::warn!(
                action = action_id,
                keystroke = %key,
                "ignoring unknown keymap key; use modifiers such as ctrl-shift followed by a character or named key"
            );
            continue;
        }
        match KeyBinding::load(key, action.boxed_clone(), None, false, None, cx) {
            Ok(binding) => bindings.push(binding),
            Err(error) => tracing::warn!(
                action = action_id,
                keystroke = %key,
                "ignoring unknown keymap key: {error}"
            ),
        }
    }
    if bindings.is_empty() {
        vec![KeyBinding::new(default, action, None)]
    } else {
        bindings
    }
}

// shortcut: standard named keys only, upgrade when platform-specific XKB keys are needed.
fn is_known_key(key: &str) -> bool {
    if key.chars().count() == 1 {
        return true;
    }
    if matches!(
        key,
        "enter"
            | "escape"
            | "tab"
            | "space"
            | "backspace"
            | "delete"
            | "left"
            | "right"
            | "up"
            | "down"
            | "pageup"
            | "pagedown"
            | "insert"
            | "home"
            | "end"
            | "back"
            | "forward"
            | "cut"
            | "copy"
            | "paste"
            | "new"
            | "open"
            | "save"
            | "shift"
            | "control"
            | "alt"
            | "platform"
            | "function"
    ) {
        return true;
    }
    key.strip_prefix('f')
        .and_then(|number| number.parse::<u8>().ok())
        .filter(|number| (1..=35).contains(number))
        .is_some_and(|number| key == format!("f{number}"))
}

pub struct Shell {
    focus: FocusHandle,
    vault: Option<VaultView>,
    error: Option<String>,
    /// App directories for a vault switch; None in unit tests that do not switch.
    app_paths: Option<AppPaths>,
    /// File, View or Settings menu open under the top bar.
    open_menu: Option<TopMenu>,
    /// The top-bar menu strip is revealed; false leaves only its trigger.
    menu_bar_open: bool,
    /// Open note tabs in strip order; each keeps its own editor and mode.
    tabs: Vec<NoteView>,
    active: Option<usize>,
    /// A dirty active tab waiting on Save / Discard / Cancel before a replace.
    pending_replace: Option<PendingReplace>,
    /// Vault-relative path of the dirty tab whose close dialog is open.
    close_prompt: Option<String>,
    /// A quit dialog is open; another quit request must not stack one.
    quit_prompt_open: bool,
    tab_scroll: ScrollHandle,
    /// Monotonic tab-read generation; a late result can never match a new tab.
    load_seq: u64,
    palette: Option<Palette>,
    pane: SidebarPane,
    tasks: TaskList,
    task_selected: usize,
    /// Inline task-pane error or refusal, cleared on the next successful toggle.
    task_message: Option<String>,
    /// Like `load_id`, but for the task query.
    task_load_id: u64,
    /// Tasks grouped by project for the Tasks pane, rebuilt on each task load.
    task_groups: Vec<TaskGroup>,
    /// The task a due-date prompt is editing; None in every other mode.
    due_prompt: Option<DuePrompt>,
    /// Due-date parse error, shown under the prompt until the next attempt.
    due_message: Option<String>,
    /// Capture error or refusal, shown under the prompt until the next attempt.
    capture_message: Option<String>,
    /// The vault's capture note, the `inbox` setting; vault-relative.
    inbox: String,
    /// Notes-pane and vault results or refusals shown as a bottom-right toast.
    notes_notice: Option<Notice>,
    /// Bumped per notice so a stale dismiss timer cannot clear a newer one.
    notice_seq: u64,
    /// New-note, new-folder and rename prompt error, shown under the prompt.
    entry_message: Option<String>,
    /// Import/export prompt error, shown under the prompt until the next attempt.
    ics_message: Option<String>,
    /// Calendar replaces the note content while open; the note view stays loaded.
    calendar: Option<CalendarView>,
    /// Garden dashboard; it shares the one view tab with the calendar and project.
    garden: Option<GardenView>,
    garden_load_id: u64,
    /// One calendar read shared by the Calendar and the open project page.
    calendar_data: CalendarLoad,
    /// The open calendar or project holds the content surface instead of the note.
    showing_view: bool,
    /// Like `load_id`, but for the calendar reload.
    calendar_load_id: u64,
    /// Event form over the calendar; None when closed.
    calendar_editor: Option<CalendarEditor>,
    /// Persistent index shared by search and backlinks.
    index_path: Option<PathBuf>,
    /// The index has been opened and rescanned for the current vault.
    index_ready: bool,
    /// A rescan is in flight; another request is ignored.
    index_rescanning: bool,
    /// Incremented per search query so a stale result cannot win.
    search_load_id: u64,
    /// Note path and query whose first match should get the caret after loading.
    pending_caret: Option<(String, String)>,
    /// Backlinks for the open note, shown in the Links pane.
    backlinks: BacklinkLoad,
    backlink_selected: usize,
    /// Like `load_id`, but for the backlink query.
    backlink_load_id: u64,
    /// Config directory, for the Settings menu's file links.
    config_dir: Option<PathBuf>,
    /// UI scale; every layout size and text size is relative to the rem size.
    zoom: f32,
    /// Where the zoom preference is kept; None in tests.
    zoom_path: Option<PathBuf>,
    /// Sidebar width in rem, changed by the edge handle.
    sidebar_width: f32,
    /// Where the sidebar width is kept; None in tests.
    sidebar_width_path: Option<PathBuf>,
    /// Which chrome panels are shown and which side the sidebar sits on.
    layout: Layout,
    /// Where the layout is kept; None in tests.
    layout_path: Option<PathBuf>,
    /// Sequence of the sidebar's current reveal or collapse; None paints it settled.
    sidebar_motion: Option<u64>,
    /// The folder whose rows are settling in, with the arm of its timer; None
    /// paints the tree settled.
    tree_reveal: Option<(String, u64)>,
    /// Vault folders the Notes tree keeps folded, by vault-relative path.
    collapsed: BTreeSet<String>,
    /// The flattened Notes tree; rebuilt on a tree change, not on every frame.
    tree: TreeRows,
    tree_scroll: VirtualListScrollHandle,
    /// The task pane renders only the rows in view, like the tree.
    task_scroll: VirtualListScrollHandle,
    /// By project or By due; the last choice is saved with the workspace.
    task_grouping: TaskGrouping,
    /// Project notes and load state for the Projects pane.
    projects: ProjectState,
    project_selected: usize,
    /// Muted line in the project list after the open project vanished.
    project_message: Option<String>,
    /// Path of the project marker whose page is open.
    project_open: Option<String>,
    /// Like `load_id`, but for the project query.
    project_load_id: u64,
    /// Inline repository refusal or write error on the open page.
    repo_message: Option<String>,
}

/// Optional app-state locations. Tests omit them or point them at temp directories.
#[derive(Default)]
pub struct ShellPaths {
    /// Persistent search index for the startup vault.
    pub index: Option<PathBuf>,
    pub zoom: Option<PathBuf>,
    pub sidebar_width: Option<PathBuf>,
    /// Config and data directories; without them the shell cannot switch vaults.
    pub app: Option<AppPaths>,
}

#[derive(Clone)]
struct DuePrompt {
    path: String,
    start: usize,
    title: String,
}

struct CalendarView {
    span: CalendarSpan,
    anchor: jiff::civil::Date,
    /// Case-insensitive category filter; None shows every event.
    category: Option<String>,
    /// Editor-open or reload error, shown under the header until the next load.
    message: Option<String>,
    /// Last import/export result, kept across the reload that follows it.
    notice: Option<String>,
}

/// Projects, open notes and the rest of the vault, grouped for the event Link picker.
type LinkSelect = SelectState<SearchableVec<SearchableGroup<String>>>;

struct CalendarEditor {
    /// Existing resource; None while creating a new event.
    source: Option<StoredCalendar>,
    uid: String,
    title: Entity<InputState>,
    date: Entity<InputState>,
    time: Entity<InputState>,
    categories: Entity<InputState>,
    link: Entity<LinkSelect>,
    /// The edited event is a series; only its stored occurrence is shown.
    recurring: bool,
    message: Option<String>,
    /// Kept so replacing the editor removes the input observers.
    _events: Vec<Subscription>,
}

impl CalendarView {
    fn new(anchor: jiff::civil::Date) -> Self {
        Self {
            span: CalendarSpan::Month,
            anchor,
            category: None,
            message: None,
            notice: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalendarSpan {
    Month,
    Week,
}

#[derive(Debug)]
enum CalendarLoad {
    Loading,
    Loaded(CalendarData),
    Error(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopMenu {
    File,
    View,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarPane {
    Notes,
    Tasks,
    Calendar,
    Projects,
    Links,
    Garden,
}

impl SidebarPane {
    /// Every pane in toolbar order. One list keeps the buttons, the labels and
    /// the info lines in step.
    const ALL: [Self; 6] = [
        Self::Notes,
        Self::Tasks,
        Self::Calendar,
        Self::Projects,
        Self::Links,
        Self::Garden,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Notes => "Notes",
            Self::Tasks => "Tasks",
            Self::Calendar => "Calendar",
            Self::Projects => "Projects",
            Self::Links => "Links",
            Self::Garden => "Garden",
        }
    }

    /// Stable test and accessibility id for the pane's toolbar button.
    fn tab_id(self) -> &'static str {
        match self {
            Self::Notes => "tab-notes",
            Self::Tasks => "tab-tasks",
            Self::Calendar => "tab-calendar",
            Self::Projects => "tab-projects",
            Self::Links => "tab-links",
            Self::Garden => "tab-garden",
        }
    }

    /// The pane icon, from the same Lucide set the kit bundles. Paths are used
    /// rather than `IconName` so panes can name icons outside the kit's subset.
    fn icon(self) -> Icon {
        let path = match self {
            Self::Notes => "icons/file-text.svg",
            Self::Tasks => "icons/circle-check.svg",
            Self::Calendar => "icons/calendar.svg",
            Self::Projects => "icons/folder.svg",
            Self::Links => "icons/external-link.svg",
            Self::Garden => "icons/sprout.svg",
        };
        Icon::default().path(path)
    }

    /// One line for the pane tooltip: what it holds, not what it is called.
    fn info(self) -> &'static str {
        match self {
            Self::Notes => "All notes in the vault",
            Self::Tasks => "Every task in the vault",
            Self::Calendar => "Events and due tasks by day",
            Self::Projects => "Project folders and their tasks",
            Self::Links => "Notes that link to this one",
            Self::Garden => "Notes as plants on folder beds",
        }
    }
}

/// Drag payload for the sidebar edge; only carried, never painted.
#[derive(Clone)]
struct SidebarResize;

impl Render for SidebarResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[derive(Debug)]
enum BacklinkLoad {
    Loading,
    Loaded(Vec<String>),
    Error(String),
}

#[derive(Debug)]
enum ProjectState {
    Loading,
    Loaded(Projects),
    Error(String),
}

/// The Projects pane's folder markers in title order.
#[derive(Debug, Default)]
struct Projects {
    folders: Vec<FolderProject>,
    /// Lowercased title to count, to show the path when a title is ambiguous.
    titles: BTreeMap<String, usize>,
    errors: Vec<ProjectFileError>,
}

#[derive(Debug)]
enum TaskList {
    Loading,
    Loaded(Vec<TaskRecord>),
    Error(String),
}

struct VaultView {
    vault: Vault,
    name: String,
    notes: Vec<String>,
    /// Folders listed even while empty, so a new one shows before its first note.
    folders: Vec<String>,
    selected: Option<usize>,
}

impl VaultView {
    fn selected_path(&self) -> Option<&str> {
        self.notes.get(self.selected?).map(String::as_str)
    }
}

#[derive(Debug)]
struct NoteView {
    path: String,
    body: NoteBody,
    /// Kept so replacing the view removes the change observers.
    _editor_events: Vec<Subscription>,
    /// Word count, recomputed for the active tab each frame it changes.
    words: WordCount,
    /// Cached dirty state, settled at the frame that paints the tab.
    dirty: bool,
    /// Set when the on-disk bytes changed under us; save asks the user to choose.
    conflict: bool,
    /// Inline save/switch error, cleared on the next successful action.
    message: Option<String>,
    /// Reading mode: the rendered view replaces the editor.
    preview: bool,
    /// The editing mode to return to from Reading: Live when true, Source when
    /// false.
    live: bool,
    /// A change or selection move asked the next frame to scroll the caret in.
    reveal_caret: bool,
    /// Host scroll for the auto-growing editor; kept per tab.
    scroll: ScrollHandle,
    /// Keeps the reading scroll across mode and tab switches.
    preview_state: Entity<TextViewState>,
    /// Incremented per read so a stale result cannot populate this tab.
    load_id: u64,
}

/// Word and character counts for one editor buffer, cached once per edit or frame.
#[derive(Debug, Default)]
struct WordCount {
    count: usize,
    chars: usize,
}

impl WordCount {
    fn new(text: &str) -> Self {
        Self {
            count: text.split_whitespace().count(),
            chars: text.chars().count(),
        }
    }

    fn count(&self) -> usize {
        self.count
    }

    fn chars(&self) -> usize {
        self.chars
    }
}

/// The active tab a dirty replace would overwrite, and the note to open.
struct PendingReplace {
    tab: usize,
    target: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenMode {
    Replace,
    NewTab,
}

/// The one non-note view tab's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewTab {
    Calendar,
    Project,
    Garden,
}

impl NoteView {
    fn loading(path: String, cx: &mut Context<Shell>) -> Self {
        Self {
            path,
            body: NoteBody::Loading,
            _editor_events: Vec::new(),
            words: WordCount::default(),
            dirty: false,
            conflict: false,
            message: None,
            preview: false,
            live: true,
            reveal_caret: false,
            scroll: ScrollHandle::new(),
            preview_state: cx.new(|cx| TextViewState::markdown("", cx)),
            load_id: 0,
        }
    }

    fn new(
        path: String,
        result: Result<NoteContent, VaultError>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let mut view = Self::loading(path, cx);
        view.set_loaded(result, window, cx);
        view
    }

    /// Replace the body with a freshly read note, clearing the previous state.
    fn set_loaded(
        &mut self,
        result: Result<NoteContent, VaultError>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) {
        let mut preview_refused = None;
        let (body, editor_events, words) = match result {
            Ok(content) => {
                let NoteContent { text, hash } = content;
                let editor = cx.new(|cx| {
                    let mut editor = EditorState::new(window, cx).with_text(text);
                    // ksic hides the gutter drag grip; see vendor/zorite-editor.
                    editor.set_grip_visible(false);
                    editor
                });
                if self.live {
                    let style = crate::theme::syntax_style(cx);
                    editor.update(cx, |editor, cx| editor.set_markdown_style(style, cx));
                }
                let events = vec![cx.subscribe_in(
                    &editor,
                    window,
                    |shell, editor, event: &EditorEvent, window, cx| {
                        match event {
                            EditorEvent::Changed => shell.note_changed(editor, cx),
                            EditorEvent::SelectionChanged => shell.note_caret_moved(editor),
                            EditorEvent::OpenWikiLink(target) => {
                                shell.follow_wikilink(target, OpenMode::Replace, window, cx)
                            }
                            EditorEvent::OpenLink(target) => {
                                shell.open_markdown_link(target, window, cx)
                            }
                            // Structural editors (math, properties, embeds) stay off.
                            _ => return,
                        }
                        cx.notify();
                    },
                )];
                // Only a tab in reading mode renders the preview, and switching to
                // it re-syncs from the editor, so opening a note parses no Markdown.
                if self.preview {
                    let text = editor.read(cx).text().to_owned();
                    let lines = preview_line_count(&text);
                    if lines > PREVIEW_MAX_LINES {
                        self.preview = false;
                        preview_refused = Some(preview_limit_message(lines));
                    } else {
                        self.preview_state.update(cx, |state, cx| {
                            state.set_text(preview_body(&text), cx);
                        });
                    }
                }
                let words = WordCount::new(editor.read(cx).text());
                let saved = editor.read(cx).text().to_owned();
                (
                    NoteBody::Loaded {
                        saved,
                        hash,
                        editor,
                    },
                    events,
                    words,
                )
            }
            Err(error) => (
                NoteBody::Error(error.to_string()),
                Vec::new(),
                WordCount::default(),
            ),
        };
        self.body = body;
        self._editor_events = editor_events;
        self.words = words;
        self.dirty = false;
        self.conflict = false;
        self.message = preview_refused;
    }

    fn is_dirty(&self, cx: &App) -> bool {
        if !self.dirty {
            return false;
        }
        match &self.body {
            // A different length is dirty without a buffer pass; deleting back to
            // the saved length needs the compare.
            NoteBody::Loaded { saved, editor, .. } => {
                let text = editor.read(cx).text();
                text.len() != saved.len() || text != saved.as_str()
            }
            _ => false,
        }
    }

    /// Refresh the reading view from a newly loaded or externally written body.
    fn sync_preview(&self, text: &str, cx: &mut Context<Shell>) {
        if !self.preview {
            return;
        }
        self.preview_state
            .update(cx, |state, cx| state.set_text(preview_body(text), cx));
    }
}

#[derive(Clone, Debug)]
enum NoteBody {
    Loading,
    Loaded {
        /// The text last read or written; compared against the editor buffer.
        saved: String,
        hash: blake3::Hash,
        editor: Entity<EditorState>,
    },
    Error(String),
}

struct Palette {
    state: Entity<CommandState>,
    mode: PaletteMode,
    /// Note paths in the order the component shows them.
    ranked: Vec<String>,
    /// Full-text hits for `Search`, in the order the component shows them.
    hits: Vec<SearchHit>,
    /// Search hit count, indexing notice, or a search error.
    status: Option<String>,
    /// Give focus back to the editor when this palette closes; the shell when false.
    return_to_editor: bool,
    /// Folder a new entry goes in, or the note a rename starts from.
    target: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PaletteMode {
    Notes,
    Commands,
    Search,
    NewNote,
    NewFolder,
    NewProject,
    UseFolder,
    MoveEntry,
    RenameNote,
    Capture,
    DueDate,
    ImportIcs,
    ExportIcs,
}

impl Shell {
    pub fn new(
        vault: Option<PathBuf>,
        paths: ShellPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let ShellPaths {
            index: index_path,
            zoom: zoom_path,
            sidebar_width: sidebar_width_path,
            app,
        } = paths;
        let zoom = zoom_path.as_deref().map_or(1.0, load_zoom);
        let sidebar_width = sidebar_width_path
            .as_deref()
            .map_or(SIDEBAR_WIDTH, load_sidebar_width);
        let layout_path = zoom_path.as_ref().map(|path| path.with_file_name("layout"));
        let layout = layout_path.as_deref().map(Layout::load).unwrap_or_default();
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = px(BASE_MONO_SIZE * zoom);
        });
        window.set_rem_size(px(BASE_FONT_SIZE * zoom));

        let (mut vault, error) = match vault.map(|path| open_vault(&path)) {
            None => (None, None),
            Some(Ok(opened)) => (
                Some(VaultView {
                    vault: opened.vault,
                    name: opened.name,
                    notes: opened.notes,
                    folders: opened.folders,
                    selected: None,
                }),
                None,
            ),
            Some(Err(error)) => (None, Some(error)),
        };
        let workspace = vault
            .as_ref()
            .map(|view| Workspace::load(view.vault.root()))
            .unwrap_or_default();
        let collapsed = vault.as_ref().map_or_else(BTreeSet::new, |view| {
            workspace
                .collapsed
                .iter()
                .filter(|folder| view.folders.binary_search(folder).is_ok())
                .cloned()
                .collect()
        });
        let task_grouping = workspace.task_grouping;
        let (mut tabs, mut active) = vault.as_ref().map_or_else(
            || (Vec::new(), None),
            |view| restore_tabs(view, &workspace, window, cx),
        );
        // A vault with no saved workspace opens its first note, as before.
        if tabs.is_empty()
            && let Some(view) = vault.as_ref()
            && let Some(first) = view.notes.first()
        {
            tabs.push(NoteView::new(
                first.clone(),
                view.vault.read_note(first),
                window,
                cx,
            ));
            active = Some(0);
        }
        if let Some(view) = vault.as_mut() {
            view.selected = active
                .and_then(|index| tabs.get(index))
                .and_then(|tab| view.notes.binary_search(&tab.path).ok());
        }
        let tree = vault.as_ref().map_or_else(TreeRows::default, |view| {
            TreeRows::build(view, &collapsed, tree_row_height(zoom))
        });
        let config_dir = app.as_ref().map(|paths| paths.config_dir().to_path_buf());
        let config = vault_config(app.as_ref(), vault.as_ref().map(|view| view.vault.root()));
        let config_notice = config_notice(&config.warnings);
        let mut shell = Self {
            focus,
            vault,
            error,
            app_paths: app,
            open_menu: None,
            menu_bar_open: false,
            tabs,
            active,
            pending_replace: None,
            close_prompt: None,
            quit_prompt_open: false,
            tab_scroll: ScrollHandle::new(),
            load_seq: 0,
            palette: None,
            pane: SidebarPane::Notes,
            tasks: TaskList::Loading,
            task_selected: 0,
            task_message: None,
            task_load_id: 0,
            task_groups: Vec::new(),
            due_prompt: None,
            due_message: None,
            capture_message: None,
            inbox: config.settings.inbox,
            notes_notice: None,
            notice_seq: 0,
            entry_message: None,
            ics_message: None,
            calendar: None,
            garden: None,
            garden_load_id: 0,
            calendar_data: CalendarLoad::Loading,
            showing_view: false,
            calendar_load_id: 0,
            calendar_editor: None,
            index_path,
            index_ready: false,
            index_rescanning: false,
            search_load_id: 0,
            pending_caret: None,
            backlinks: BacklinkLoad::Loaded(Vec::new()),
            backlink_selected: 0,
            backlink_load_id: 0,
            config_dir,
            zoom,
            zoom_path,
            sidebar_width,
            sidebar_width_path,
            layout,
            layout_path,
            sidebar_motion: None,
            tree_reveal: None,
            collapsed,
            tree,
            tree_scroll: VirtualListScrollHandle::new(),
            task_scroll: VirtualListScrollHandle::new(),
            task_grouping,
            projects: ProjectState::Loading,
            project_selected: 0,
            project_message: None,
            project_open: None,
            project_load_id: 0,
            repo_message: None,
        };
        // An unreadable settings or keymap file keeps defaults; say so where it is seen.
        if let Some(notice) = config_notice {
            shell.show_notice(notice, cx);
        }
        shell
    }

    /// Show an action result as the window's one toast. A confirmation schedules
    /// its own dismissal; a refusal stays until the next action clears it.
    fn show_notice(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let dismisses = notice.tone == NoticeTone::Info;
        self.notes_notice = Some(notice);
        self.notice_seq = self.notice_seq.wrapping_add(1);
        if !dismisses {
            return;
        }
        let seq = self.notice_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_DURATION).await;
            this.update(cx, |this, cx| {
                if this.notice_seq == seq {
                    this.notes_notice = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn vault_root(&self) -> Option<&Path> {
        self.vault.as_ref().map(|view| view.vault.root())
    }

    fn active_tab(&self) -> Option<&NoteView> {
        self.tabs.get(self.active?)
    }

    /// Persist open tabs, the active note and folded folders in the vault's
    /// `.ksic/workspace.json`. A failed save is logged: it costs state, not notes.
    fn save_workspace(&self) {
        let Some(view) = self.vault.as_ref() else {
            return;
        };
        let workspace = Workspace {
            tabs: self.tabs.iter().map(|tab| tab.path.clone()).collect(),
            active: self.active_tab().map(|tab| tab.path.clone()),
            collapsed: self.collapsed.clone(),
            task_grouping: self.task_grouping,
        };
        if let Err(error) = workspace.save(view.vault.root()) {
            tracing::warn!(%error, "could not save workspace state");
        }
    }

    fn active_tab_mut(&mut self) -> Option<&mut NoteView> {
        self.tabs.get_mut(self.active?)
    }

    fn tab_index(&self, path: &str) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.path == path)
    }

    fn tab_for_editor(&mut self, editor: &Entity<EditorState>) -> Option<&mut NoteView> {
        self.tabs.iter_mut().find(|tab| {
            matches!(
                &tab.body,
                NoteBody::Loaded { editor: tab_editor, .. }
                    if tab_editor.entity_id() == editor.entity_id()
            )
        })
    }

    /// A user edit landed in the buffer: settle dirty and words at once so a
    /// close or tab switch in the same turn still sees the unsaved bytes.
    fn note_changed(&mut self, editor: &Entity<EditorState>, cx: &App) {
        if let Some(note) = self.tab_for_editor(editor) {
            note.reveal_caret = true;
            if let NoteBody::Loaded { saved, editor, .. } = &note.body {
                let text = editor.read(cx).text();
                note.dirty = text != saved.as_str();
                note.words = WordCount::new(text);
            }
        }
    }

    /// An edit or caret move asks the next frame to scroll the caret into view.
    fn note_caret_moved(&mut self, editor: &Entity<EditorState>) {
        if let Some(note) = self.tab_for_editor(editor) {
            note.reveal_caret = true;
        }
    }

    /// Settle the active tab's buffer: dirty, word and character counts for this frame.
    ///
    /// shortcut: the active note's counts rescan the buffer on every painted frame;
    /// upgrade if 400 KB typing frames measure over the spike gate.
    fn refresh_word_counts(&mut self, cx: &App) {
        let Some(note) = self.active.and_then(|index| self.tabs.get_mut(index)) else {
            return;
        };
        let NoteBody::Loaded { saved, editor, .. } = &note.body else {
            return;
        };
        let text = editor.read(cx).text();
        note.dirty = text != saved.as_str();
        note.words = WordCount::new(text);
    }

    /// A dashboard replaces the note content while a tab stays active.
    fn is_dashboard_open(&self) -> bool {
        self.showing_view
            && (self.calendar.is_some() || self.project_open.is_some() || self.garden.is_some())
    }

    /// Point the sidebar highlight at the active tab, when its note is listed.
    fn sync_selection(&mut self) {
        let Some(path) = self.active_tab().map(|tab| tab.path.clone()) else {
            return;
        };
        if let Some(vault) = &mut self.vault {
            // `notes` is sorted, so search it instead of scanning on every tab move.
            vault.selected = vault
                .notes
                .binary_search_by(|note| note.as_str().cmp(&path))
                .ok();
        }
    }
}

pub(super) fn open_vault(path: &Path) -> Result<OpenedVault, String> {
    let vault = Vault::open(path).map_err(|error| error.to_string())?;
    let name = vault
        .root()
        .file_name()
        .and_then(|name| name.to_str())
        .map_or_else(|| vault.root().display().to_string(), str::to_owned);
    let entries = vault.list_entries().map_err(|error| error.to_string())?;
    Ok(OpenedVault {
        vault,
        name,
        notes: entries.notes,
        folders: entries.folders,
    })
}

/// Reopen the saved note tabs, skipping notes that are gone; no saved tabs means
/// none, which lets a vault switch start clean.
fn restore_tabs(
    view: &VaultView,
    workspace: &Workspace,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> (Vec<NoteView>, Option<usize>) {
    let mut paths: Vec<String> = Vec::new();
    for path in &workspace.tabs {
        if !paths.contains(path) && view.notes.binary_search(path).is_ok() {
            paths.push(path.clone());
        }
    }
    let active = workspace
        .active
        .as_ref()
        .and_then(|active| paths.iter().position(|path| path == active))
        .or_else(|| (!paths.is_empty()).then_some(0));
    // shortcut: restored tabs read on the UI thread like the startup note; upgrade
    // if a large workspace of big notes makes startup visible.
    let tabs = paths
        .iter()
        .map(|path| NoteView::new(path.clone(), view.vault.read_note(path), window, cx))
        .collect();
    (tabs, active)
}

/// A freshly read vault: the handle plus the two lists the tree renders.
pub(super) struct OpenedVault {
    vault: Vault,
    name: String,
    notes: Vec<String>,
    folders: Vec<String>,
}

mod calendar;
mod commands;
mod content;
mod dialogs;
mod editor;
pub(crate) mod format;
mod garden;
mod layout;
mod motion;
mod palette;
mod panes;
mod projects;
mod render;
mod rows;
mod sidebar;
mod status_bar;
mod tabs;
mod tasks;
#[cfg(test)]
mod tests;
mod top_bar;
mod tree;
mod vault;

use dialogs::UnsavedPrompt;
use format::*;
use garden::GardenView;
use layout::*;
use rows::*;
use tree::*;
