//! The application shell: sidebar, note list, content pane and status bar.
//!
//! Note bodies are read from the filesystem in the background so a large or slow
//! file never blocks the UI thread. Full-text search reads the persistent SQLite
//! index in the background; the notes themselves remain the source of truth.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::calendar_view::{self, CALENDAR_DIR, CalendarData};
use app_calendar::{
    CalendarFile, CalendarStore, EventFields, EventTime, StoreError, StoredCalendar, export_file,
    import_file,
};
use app_core::index::{Index, Resolver, SearchHit, TaskQuery, TaskRecord};
use app_core::task::TaskStatus;
use app_core::vault::{NoteContent, Vault, VaultError};
use app_git::{
    FollowUp, FollowUpState, Forge, GitHubForge, LinkState, RepoSnapshot, parse_follow_up,
};
use app_projects::{self, FolderProject, ProjectFileError, ProjectList, ProjectRecord};
use app_runtime::workspace::Workspace;
use app_runtime::{AppPaths, Keymap};
use app_sync::secrets::{self, SecretKind};
use gpui_kit::base::{
    HandleEdge, InteractiveElementExt as _, Selectable, VirtualListScrollHandle, resize_handle,
    v_virtual_list,
};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::dialog::{DialogEntrance, DialogFooter, DialogTitle};
use gpui_kit::component::input::{
    Editor, EditorState, Input, InputEditsEvent, InputEvent, InputState, Redo, Rope, Undo,
};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Sizable, WindowExt as _, status_bar::StatusBar,
};
use gpui_kit::{
    Action, Animation, AnimationExt as _, AnyElement, App, AppContext, Axis, ClickEvent, Context,
    DragMoveEvent, Entity, FocusHandle, Focusable, Hsla, IntoElement, KeyBinding, KeyDownEvent,
    Keystroke, ParentElement, Pixels, Render, Role, ScrollHandle, SharedString, Size, Styled,
    Subscription, TestSupportExt, WeakEntity, Window, div, prelude::*, px, relative, rems, size,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

gpui_kit::actions!(palette, [DismissPalette, OpenCommands, OpenNotes, Quit]);
gpui_kit::actions!(search, [OpenSearch]);
gpui_kit::actions!(vault, [ReloadNotes]);
gpui_kit::actions!(view, [ShowNotes, ZoomIn, ZoomOut, ZoomReset]);
gpui_kit::actions!(
    note,
    [NewNote, SaveNote, TogglePreview, OpenLink, OpenInNewTab]
);
gpui_kit::actions!(tasks, [ToggleTasks, ToggleAgenda, QuickCapture]);
gpui_kit::actions!(projects, [ToggleProjects]);
gpui_kit::actions!(followups, [RefreshFollowUps]);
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
const RAW_MODE: &str = "Raw";
const PREVIEW_MODE: &str = "Preview";
/// The pinned renderer keeps roughly 45 KB per rendered block; past this many
/// non-empty lines a preview can cost hundreds of MB, so the raw editor stays.
// shortcut: a flat line limit, upgrade when the pinned renderer's per-block cost
// drops or a virtualized preview lands.
const PREVIEW_MAX_LINES: usize = 1_000;
/// Base sizes the zoom level multiplies; keep in step with `theme::init`.
const BASE_FONT_SIZE: f32 = 16.0;
const BASE_MONO_SIZE: f32 = 13.0;
/// One tree row, in rems; the virtual list needs the pixel height up front.
const TREE_ROW_REMS: f32 = 1.625;
/// Sidebar width in rem at first launch, and the bounds a drag clamps to.
const SIDEBAR_WIDTH: f32 = 15.5;
const SIDEBAR_MIN_WIDTH: f32 = 10.;
const SIDEBAR_MAX_WIDTH: f32 = 30.;

/// shortcut: one fixed capture note at the vault root, upgrade when settings gain a
/// configurable capture target or daily notes.
const CAPTURE_NOTE: &str = "Inbox.md";

/// Fixed command set; label and action travel together so reordering is safe.
/// Navigation comes first: the palette is also how a keyboard user reaches every
/// pane, not only the ten original note actions.
const COMMANDS: [(&str, CommandId); 17] = [
    ("Go to note", CommandId::Notes),
    ("Search notes", CommandId::SearchNotes),
    ("New note", CommandId::NewNote),
    ("New folder", CommandId::NewFolder),
    ("New project", CommandId::NewProject),
    ("Use folder as project", CommandId::UseFolder),
    ("Capture task", CommandId::CaptureTask),
    ("New calendar event", CommandId::NewEvent),
    ("Go to calendar", CommandId::Calendar),
    ("Go to tasks", CommandId::Tasks),
    ("Go to agenda", CommandId::Agenda),
    ("Go to projects", CommandId::Projects),
    ("Open in new tab", CommandId::OpenInNewTab),
    ("Reload notes", CommandId::ReloadNotes),
    ("Import ICS", CommandId::ImportIcs),
    ("Export ICS", CommandId::ExportIcs),
    ("Quit", CommandId::Quit),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommandId {
    Notes,
    Tasks,
    Agenda,
    Calendar,
    Projects,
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
    NewEvent,
    OpenInNewTab,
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
    "tasks::ToggleTasks",
    "tasks::ToggleAgenda",
    "tasks::QuickCapture",
    "projects::ToggleProjects",
    "followups::RefreshFollowUps",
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

/// The toast's entrance: short enough to read as immediate rather than animated.
const NOTICE_ENTER_DURATION: Duration = Duration::from_millis(140);

pub fn init(cx: &mut App, keymap: &Keymap) {
    let mut bindings = vec![
        KeyBinding::new("f5", TogglePreview, None),
        KeyBinding::new("ctrl-enter", OpenLink, None),
        KeyBinding::new("ctrl-shift-enter", OpenInNewTab, None),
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
        "followups::RefreshFollowUps",
        "ctrl-shift-r",
        RefreshFollowUps,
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
    /// Capture error or refusal, shown under the prompt until the next attempt.
    capture_message: Option<String>,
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
    /// Vault folders the Notes tree keeps folded, by vault-relative path.
    collapsed: BTreeSet<String>,
    /// The flattened Notes tree; rebuilt on a tree change, not on every frame.
    tree: TreeRows,
    tree_scroll: VirtualListScrollHandle,
    /// The task pane renders only the rows in view, like the tree.
    task_scroll: VirtualListScrollHandle,
    /// The agenda keeps its own scroll position; it shares only the task data.
    agenda_scroll: VirtualListScrollHandle,
    /// Project notes and load state for the Projects pane.
    projects: ProjectState,
    project_selected: usize,
    /// Muted line in the project list after the open project vanished.
    project_message: Option<String>,
    /// Path of the project marker or legacy note whose page is open.
    project_open: Option<String>,
    /// Index into `tasks` for the page's task selection.
    project_task_selected: usize,
    /// Like `load_id`, but for the project query.
    project_load_id: u64,
    /// Git snapshot for the open project's one repository.
    repo_load: RepoLoad,
    /// Project path the snapshot belongs to.
    repo_project: Option<String>,
    /// Inline repository refusal or write error on the open page.
    repo_message: Option<String>,
    /// Like `load_id`, but for the repo snapshot read.
    repo_load_id: u64,
    /// Resolved states for task `follow-up:` links, keyed by the raw URL.
    follow_ups: FollowUpLoad,
    /// Last refresh result or error, shown in the sidebar.
    follow_ups_message: Option<String>,
    /// Injectable forge for tests and future providers; GitHub when None.
    forge: Option<Arc<dyn Forge>>,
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

struct CalendarView {
    span: CalendarSpan,
    anchor: jiff::civil::Date,
    data: CalendarLoad,
    /// Editor-open or reload error, shown under the header until the next load.
    message: Option<String>,
    /// Last import/export result, kept across the reload that follows it.
    notice: Option<String>,
}

struct CalendarEditor {
    /// Existing resource; None while creating a new event.
    source: Option<StoredCalendar>,
    uid: String,
    title: Entity<InputState>,
    date: Entity<InputState>,
    time: Entity<InputState>,
    message: Option<String>,
    /// Kept so replacing the editor removes the input observers.
    _events: Vec<Subscription>,
}

impl CalendarView {
    fn new(anchor: jiff::civil::Date) -> Self {
        Self {
            span: CalendarSpan::Month,
            anchor,
            data: CalendarLoad::Loading,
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
    Agenda,
    Calendar,
    Projects,
    Links,
}

impl SidebarPane {
    /// Every pane in toolbar order. One list keeps the buttons, the labels and
    /// the info lines in step.
    const ALL: [Self; 6] = [
        Self::Notes,
        Self::Tasks,
        Self::Agenda,
        Self::Calendar,
        Self::Projects,
        Self::Links,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Notes => "Notes",
            Self::Tasks => "Tasks",
            Self::Agenda => "Agenda",
            Self::Calendar => "Calendar",
            Self::Projects => "Projects",
            Self::Links => "Links",
        }
    }

    /// Stable test and accessibility id for the pane's toolbar button.
    fn tab_id(self) -> &'static str {
        match self {
            Self::Notes => "tab-notes",
            Self::Tasks => "tab-tasks",
            Self::Agenda => "tab-agenda",
            Self::Calendar => "tab-calendar",
            Self::Projects => "tab-projects",
            Self::Links => "tab-links",
        }
    }

    /// The pane icon, from the same Lucide set the kit bundles. Paths are used
    /// rather than `IconName` so panes can name icons outside the kit's subset.
    fn icon(self) -> Icon {
        let path = match self {
            Self::Notes => "icons/file-text.svg",
            Self::Tasks => "icons/circle-check.svg",
            Self::Agenda => "icons/list-todo.svg",
            Self::Calendar => "icons/calendar.svg",
            Self::Projects => "icons/folder.svg",
            Self::Links => "icons/external-link.svg",
        };
        Icon::default().path(path)
    }

    /// One line for the pane tooltip: what it holds, not what it is called.
    fn info(self) -> &'static str {
        match self {
            Self::Notes => "All notes in the vault",
            Self::Tasks => "Every task in the vault",
            Self::Agenda => "Open tasks by date",
            Self::Calendar => "Events by day and month",
            Self::Projects => "Milestones, repos and follow-ups",
            Self::Links => "Notes that link to this one",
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

/// The Projects pane's merged list: folder projects and legacy notes in title order.
#[derive(Debug, Default)]
struct Projects {
    folders: Vec<FolderProject>,
    legacy: Vec<ProjectRecord>,
    order: Vec<ProjectKey>,
    /// Lowercased title to count, to show the path when a title is ambiguous.
    titles: BTreeMap<String, usize>,
    errors: Vec<ProjectFileError>,
}

#[derive(Clone, Copy, Debug)]
enum ProjectKey {
    Folder(usize),
    Legacy(usize),
}

#[derive(Debug)]
enum RepoLoad {
    Idle,
    Loading,
    Loaded(Vec<RepoView>),
}

#[derive(Clone, Debug)]
struct RepoView {
    path: String,
    result: Result<RepoSnapshot, String>,
}

#[derive(Debug, Default)]
enum FollowUpLoad {
    #[default]
    Idle,
    Loading,
    Loaded(BTreeMap<String, FollowUpView>),
}

#[derive(Clone, Debug)]
struct FollowUpView {
    result: Result<FollowUpState, String>,
}

impl FollowUpLoad {
    /// Short label appended to a task row, when a state is known for `raw`.
    fn state(&self, raw: Option<&str>) -> Option<String> {
        let raw = raw?;
        let FollowUpLoad::Loaded(states) = self else {
            return None;
        };
        Some(match &states.get(raw)?.result {
            Ok(state) => format!("follow-up {}", state.state.as_str()),
            Err(_) => "follow-up error".to_owned(),
        })
    }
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
    /// Word count and the text it was counted from; edits update it in place.
    words: WordCount,
    /// A change event may have skipped the edit batch (undo and redo do).
    pending_change: bool,
    /// An edit batch updated `words` since the last frame.
    edits_applied: bool,
    /// Cached dirty state; edits set it, undo/redo recompute it next frame.
    dirty: bool,
    /// Set when the on-disk bytes changed under us; save asks the user to choose.
    conflict: bool,
    /// Inline save/switch error, cleared on the next successful action.
    message: Option<String>,
    /// Raw editor or rendered Markdown, per tab.
    preview: bool,
    /// Keeps the reading scroll across mode and tab switches.
    preview_state: Entity<TextViewState>,
    /// Incremented per read so a stale result cannot populate this tab.
    load_id: u64,
}

/// Incrementally maintained word count for one editor buffer.
#[derive(Debug, Default)]
struct WordCount {
    count: usize,
    text: Rope,
}

impl WordCount {
    fn new(text: &Rope) -> Self {
        Self {
            count: words_in_range(text, 0..text.len()),
            text: text.clone(),
        }
    }

    fn count(&self) -> usize {
        self.count
    }

    /// Apply one batch in order; each entry carries the text after that edit.
    ///
    /// An edit can be delivered after a later frame already recounted the text
    /// (undo queues its events), so a range that does not fit the cached text
    /// falls back to the batch's final text instead of applying a stale delta.
    fn apply(&mut self, edits: &InputEditsEvent) {
        let Some((_, last_text)) = edits.edits().last() else {
            return;
        };
        for (edit, text) in edits.edits() {
            if edit.start_byte > edit.old_end_byte
                || edit.start_byte > edit.new_end_byte
                || edit.old_end_byte > self.text.len()
                || edit.new_end_byte > text.len()
                || self.text.len() + edit.new_end_byte - edit.old_end_byte != text.len()
            {
                self.count = words_in_range(last_text, 0..last_text.len());
                self.text = last_text.clone();
                return;
            }
            let old = words_around(&self.text, edit.start_byte, edit.old_end_byte);
            let new = words_around(text, edit.start_byte, edit.new_end_byte);
            self.count = self.count - old + new;
            self.text = text.clone();
        }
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

impl NoteView {
    fn loading(path: String, cx: &mut Context<Shell>) -> Self {
        Self {
            path,
            body: NoteBody::Loading,
            _editor_events: Vec::new(),
            words: WordCount::default(),
            pending_change: false,
            edits_applied: false,
            dirty: false,
            conflict: false,
            message: None,
            preview: false,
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
                    EditorState::new(window, cx)
                        // syntect: Markdown headings, emphasis, code and links.
                        .language("markdown")
                        .line_number(false)
                        .folding(false)
                        .default_value(text)
                });
                let events = vec![
                    cx.subscribe(&editor, |shell, editor, event: &InputEditsEvent, cx| {
                        shell.note_edited(&editor, event, cx);
                        cx.notify();
                    }),
                    cx.subscribe(&editor, |shell, editor, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            shell.note_changed(&editor);
                            cx.notify();
                        }
                    }),
                ];
                // Only a tab in reading mode renders the preview, and switching to
                // it re-syncs from the editor, so opening a note parses no Markdown.
                if self.preview {
                    let text = editor.read(cx).value();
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
                let saved = editor.read(cx).text().clone();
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
        self.pending_change = false;
        self.edits_applied = false;
        self.dirty = false;
        self.conflict = false;
        self.message = preview_refused;
    }

    fn is_dirty(&self, cx: &App) -> bool {
        if self.pending_change {
            return self.compute_dirty(cx);
        }
        if !self.dirty {
            return false;
        }
        match &self.body {
            // A different length is dirty without a buffer pass; deleting back to
            // the saved length needs the compare.
            NoteBody::Loaded { saved, editor, .. } => {
                let text = editor.read(cx).text();
                text.len() != saved.len() || text != saved
            }
            _ => false,
        }
    }

    fn compute_dirty(&self, cx: &App) -> bool {
        match &self.body {
            NoteBody::Loaded { saved, editor, .. } => {
                let text = editor.read(cx).text();
                text.len() != saved.len() || text != saved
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
        /// The bytes last read or written, shared with the editor's rope so a tab
        /// keeps one copy of its note rather than a `String` and a rope.
        saved: Rope,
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
            TreeRows::build(
                &view.folders,
                &view.notes,
                &collapsed,
                tree_row_height(zoom),
            )
        });
        let config_dir = app.as_ref().map(|paths| paths.config_dir().to_path_buf());
        Self {
            focus,
            vault,
            error,
            app_paths: app,
            open_menu: None,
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
            capture_message: None,
            notes_notice: None,
            notice_seq: 0,
            entry_message: None,
            ics_message: None,
            calendar: None,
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
            collapsed,
            tree,
            tree_scroll: VirtualListScrollHandle::new(),
            task_scroll: VirtualListScrollHandle::new(),
            agenda_scroll: VirtualListScrollHandle::new(),
            projects: ProjectState::Loading,
            project_selected: 0,
            project_message: None,
            project_open: None,
            project_task_selected: 0,
            project_load_id: 0,
            repo_load: RepoLoad::Idle,
            repo_project: None,
            repo_message: None,
            repo_load_id: 0,
            follow_ups: FollowUpLoad::Idle,
            follow_ups_message: None,
            forge: None,
        }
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

    fn active_tab(&self) -> Option<&NoteView> {
        self.tabs.get(self.active?)
    }

    /// Persist open tabs, the active note and folded folders in the vault's
    /// `.sic/workspace.json`. A failed save is logged: it costs state, not notes.
    fn save_workspace(&self) {
        let Some(view) = self.vault.as_ref() else {
            return;
        };
        let workspace = Workspace {
            tabs: self.tabs.iter().map(|tab| tab.path.clone()).collect(),
            active: self.active_tab().map(|tab| tab.path.clone()),
            collapsed: self.collapsed.clone(),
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

    /// Apply one edit batch to the tab's word count and dirty state.
    fn note_edited(&mut self, editor: &Entity<EditorState>, edits: &InputEditsEvent, cx: &App) {
        let Some(note) = self.tab_for_editor(editor) else {
            return;
        };
        note.words.apply(edits);
        note.edits_applied = true;
        // A different length is dirty without a buffer pass; an edit back to the
        // saved length needs the compare so deleting what was typed clears it.
        note.dirty = match &note.body {
            NoteBody::Loaded { saved, editor, .. } => {
                let text = editor.read(cx).text();
                text.len() != saved.len() || text != saved
            }
            _ => false,
        };
    }

    /// Some changes (deletes, undo, redo) arrive without an edit batch.
    fn note_changed(&mut self, editor: &Entity<EditorState>) {
        if let Some(note) = self.tab_for_editor(editor) {
            note.pending_change = true;
        }
    }

    /// Undo and redo change the buffer without an edit batch; recount next frame.
    pub(super) fn mark_active_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(note) = self.active.and_then(|index| self.tabs.get_mut(index)) {
            note.pending_change = true;
            note.edits_applied = false;
        }
        cx.notify();
    }

    /// Re-count words for changes that skipped `InputEditsEvent`; an edit batch
    /// already applied its delta.
    fn refresh_word_counts(&mut self, cx: &App) {
        for note in &mut self.tabs {
            if note.pending_change {
                note.pending_change = false;
                if !note.edits_applied
                    && let NoteBody::Loaded { editor, .. } = &note.body
                {
                    note.words = WordCount::new(editor.read(cx).text());
                }
                note.dirty = note.compute_dirty(cx);
                note.edits_applied = false;
            }
            // A delete can return a dirty buffer to the saved length without an
            // edit batch; the compare is one pass only in that same-length case.
            if note.dirty
                && let NoteBody::Loaded { saved, editor, .. } = &note.body
            {
                let text = editor.read(cx).text();
                if text.len() == saved.len() {
                    note.dirty = text != saved;
                }
            }
        }
    }

    /// A dashboard replaces the note content while a tab stays active.
    fn is_dashboard_open(&self) -> bool {
        self.showing_view && (self.calendar.is_some() || self.project_open.is_some())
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
mod format;
mod layout;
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
use layout::*;
use rows::*;
use tree::*;
