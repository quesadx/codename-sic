use super::*;
use app_core::fs;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::test::{ClickOptions, TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, Point, TestAppContext, size};
use tempfile::TempDir;

/// How the tests read the shell's tabs. The tab model lives behind these, so
/// swapping it never touches an assertion.
impl Shell {
    /// Open note tabs.
    fn note_count(&self) -> usize {
        self.notes().count()
    }

    fn note_at(&self, index: usize) -> &NoteView {
        self.notes()
            .nth(index)
            .expect("a note tab at that position")
    }

    fn note_at_mut(&mut self, index: usize) -> &mut NoteView {
        self.notes_mut()
            .nth(index)
            .expect("a note tab at that position")
    }

    fn note_at_mut_opt(&mut self, index: usize) -> Option<&mut NoteView> {
        self.notes_mut().nth(index)
    }

    /// Path of the note you are in, selected or kept behind a view.
    fn active_note_path(&self) -> Option<String> {
        self.active_tab().map(|tab| tab.path.clone())
    }

    /// A view (calendar, project page or garden) is the selected tab.
    fn view_active(&self) -> bool {
        self.view_selected()
    }

    fn calendar_tab(&self) -> Option<&CalendarView> {
        self.calendar_view()
    }

    /// Folder of the open project hub, whether or not it is selected.
    fn project_tab(&self) -> Option<String> {
        self.project_folder().map(str::to_owned)
    }

    /// Strip index of the first view tab.
    fn view_tab_index(&self) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.as_note().is_none())
    }

    /// Title of the project page tab.
    fn project_tab_title_for_test(&self) -> Option<String> {
        self.project_folder()
            .map(|folder| self.project_title(folder))
    }

    /// Open a project hub tab for `folder` without selecting it or loading data.
    fn set_project_tab(&mut self, folder: &str) {
        self.tabs.push(Tab::Project(ProjectTab {
            folder: folder.to_owned(),
        }));
    }
}

fn open_shell(vault: Option<PathBuf>, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_with_keymap(vault, &Keymap::default(), cx)
}

fn open_shell_with_keymap(
    vault: Option<PathBuf>,
    keymap: &Keymap,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_with_index_keymap(vault, keymap, None, cx)
}

fn open_shell_with_index(
    vault: Option<PathBuf>,
    index: PathBuf,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_with_index_keymap(vault, &Keymap::default(), Some(index), cx)
}

fn open_shell_with_index_keymap(
    vault: Option<PathBuf>,
    keymap: &Keymap,
    index: Option<PathBuf>,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_with_paths_keymap(
        vault,
        keymap,
        ShellPaths {
            index,
            ..Default::default()
        },
        cx,
    )
}

fn open_shell_with_paths(
    vault: Option<PathBuf>,
    paths: ShellPaths,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_with_paths_keymap(vault, &Keymap::default(), paths, cx)
}

fn open_shell_with_paths_keymap(
    vault: Option<PathBuf>,
    keymap: &Keymap,
    paths: ShellPaths,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    // Most tests predate Home and start on the first note; `open_home_shell` opts out.
    open_shell_start(vault, keymap, paths, true, cx)
}

fn open_shell_start(
    vault: Option<PathBuf>,
    keymap: &Keymap,
    paths: ShellPaths,
    first_note: bool,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    cx.update(gpui_kit::init);
    cx.update(|cx| crate::shell::init(cx, keymap));
    START_ON_FIRST_NOTE.with(|flag| flag.set(first_note));
    let mut shell = None;
    let window = cx.open_window(size(px(800.), px(600.)), |window, cx| {
        let view = cx.new(|cx| Shell::new(vault, paths, window, cx));
        shell = Some(view.clone());
        gpui_kit::base::Root::new(view, window, cx)
    });
    (window.into(), shell.expect("the window ran its builder"))
}

/// A shell that starts as the app does: on Home when nothing restores.
fn open_home_shell(
    vault: &Path,
    paths: ShellPaths,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_start(
        Some(vault.to_path_buf()),
        &Keymap::default(),
        paths,
        false,
        cx,
    )
}

/// Open the right panel, as the View menu does.
fn open_right_panel(handle: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.toggle_right_panel(window, cx));
    })
    .expect("open the right panel");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture dir");
    fs::write(path, contents).expect("fixture file");
}

/// Reveal the top-bar menu strip and let its entrance settle, so its menu
/// cells can be clicked by pointer in tests.
fn reveal_menu_bar(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        if window.try_find("menu-file").is_none() {
            window.click("menu-bar-toggle", cx);
        }
    })
    .expect("reveal the menu bar");
    cx.executor().advance_clock(motion::ENTER * 4);
    cx.run_until_parked();
}

fn git(directory: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(directory)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A one-commit repository at `path` on branch `main`.
fn init_repo(path: &Path) {
    fs::create_dir_all(path).expect("repo dir");
    git(path, &["init", "-b", "main"]);
    git(path, &["config", "user.email", "test@example.com"]);
    git(path, &["config", "user.name", "Test"]);
    fs::write(path.join("README.md"), "# Repo\n").expect("readme");
    git(path, &["add", "README.md"]);
    git(path, &["commit", "-m", "initial"]);
}

fn fixture_vault() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("zeta.md"), "zeta");
    write(&temp.path().join("alpha.md"), "alpha");
    write(&temp.path().join("folder/beta.md"), "beta");
    temp
}

fn task_record(
    path: &str,
    status: &str,
    title: &str,
    due: Option<&str>,
    start: usize,
) -> TaskRecord {
    TaskRecord {
        path: path.to_owned(),
        status: status.to_owned(),
        title: title.to_owned(),
        scheduled: None,
        due: due.map(str::to_owned),
        priority: None,
        start,
        end: start + 10,
        title_start: start + 6,
        title_end: start + 10,
    }
}

fn note_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n\n- one\n- two");
    write(&temp.path().join("folder/beta.md"), "Beta body\n");
    temp
}

fn active_note(shell: &Shell) -> &NoteView {
    shell.active_tab().expect("note view")
}

fn active_editor(shell: &Shell) -> Entity<EditorState> {
    match &active_note(shell).body {
        NoteBody::Loaded { editor, .. } => editor.clone(),
        other => panic!("note is not loaded: {other:?}"),
    }
}

fn tab_paths(shell: &Shell) -> Vec<String> {
    shell.notes().map(|tab| tab.path.clone()).collect()
}

fn active_path(shell: &Shell) -> Option<String> {
    shell.active_tab().map(|tab| tab.path.clone())
}

fn tab_dirty(window: &Window, shell: &Shell, _cx: &App) -> bool {
    active_path(shell).is_some_and(|path| window.try_find(format!("tab-dirty:{path}")).is_some())
}

fn loaded_note(shell: &Shell) -> (String, NoteContent) {
    let note = active_note(shell);
    match &note.body {
        NoteBody::Loaded { saved, hash, .. } => (
            note.path.clone(),
            NoteContent {
                text: saved.to_string(),
                hash: *hash,
            },
        ),
        other => panic!("note is not loaded: {other:?}"),
    }
}

fn editor_value(shell: &Shell, cx: &App) -> String {
    active_editor(shell).read(cx).value().to_string()
}

fn palette_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Home.md"), "home");
    write(&temp.path().join("ahme.md"), "also matches");
    write(&temp.path().join("zeta.md"), "zeta");
    temp
}

fn search_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("alpha.md"),
        "# Alpha\n\nthe needle sits here\n",
    );
    write(
        &temp.path().join("folder/beta.md"),
        "# Beta\n\nanother note\n",
    );
    temp
}

/// Let the debounced query and its background index read finish.
fn settle_search(cx: &mut TestAppContext) {
    cx.run_until_parked();
    cx.executor().advance_clock(SEARCH_DEBOUNCE);
    cx.run_until_parked();
}

fn command_rows(window: &Window) -> Vec<String> {
    window
        .find_all_by_role(Role::ListBoxOption)
        .into_iter()
        .filter_map(|row| row.label().map(str::to_owned))
        .collect()
}

fn menu_rows(window: &Window) -> Vec<String> {
    window
        .find_all_by_role(Role::MenuItem)
        .into_iter()
        .filter_map(|row| row.label().map(str::to_owned))
        .collect()
}

fn link_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("alpha.md"),
        "# Alpha\n\nSee [[folder/beta|the beta]] and [[folder/beta#Beta]] too.\n",
    );
    write(
        &temp.path().join("folder/beta.md"),
        "# Beta\n\nBack to [[alpha]].\n",
    );
    temp
}

/// Put the editor caret at a byte offset, without changing the buffer.
fn set_caret(shell: &Entity<Shell>, offset: usize, cx: &mut TestAppContext) {
    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    cx.update(|cx| {
        editor.update(cx, |state, cx| state.set_cursor(offset, cx));
    });
}

fn press_ctrl_enter(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-enter", cx);
    })
    .expect("open link");
    cx.run_until_parked();
}

/// Emit an editor event as zorite does for a link click, without hit-testing text.
fn emit_editor_event(shell: &Entity<Shell>, event: EditorEvent, cx: &mut TestAppContext) {
    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    cx.update(|cx| editor.update(cx, |_, cx| cx.emit(event)));
    cx.run_until_parked();
}

/// Press Enter to focus the editor, then append `text` to the buffer.
fn append_to_editor(handle: AnyWindowHandle, text: &str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.press("ctrl-end", cx);
        window.input(text, cx);
    })
    .expect("edit note");
}

fn painted_text(window: &Window) -> Vec<String> {
    gpui_kit::base::test_support::texts(window)
        .into_iter()
        .filter(|snapshot| snapshot.visible())
        .map(|snapshot| snapshot.text().to_owned())
        .collect()
}

fn task_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("alpha.md"),
        "# Alpha\n\n- [ ] alpha task 📅 2026-11-20 project: app\n\
             - [x] done task 📅 2026-11-19\n\
             - [ ] later task ⏫\n",
    );
    write(
        &temp.path().join("folder/beta.md"),
        "- [ ] beta task ⏳ 2026-11-21 repo: sic follow-up: #42\n",
    );
    temp
}

fn open_tasks_tab(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-t", cx);
    })
    .expect("open tasks");
    cx.run_until_parked();
}

/// Open the Tasks tab on one filter, with the lists loaded.
fn open_tasks_filtered(
    handle: AnyWindowHandle,
    shell: &Entity<Shell>,
    filter: TaskFilter,
    cx: &mut TestAppContext,
) {
    open_tasks_tab(handle, cx);
    shell.update(cx, |shell, cx| shell.set_task_filter(filter, cx));
    cx.run_until_parked();
}

/// A vault with one open task per due group, plus a done and a cancelled task.
fn due_fixture() -> (TempDir, String, String, String) {
    let today = jiff::ZonedDateTime::now().date();
    let yesterday = today.yesterday().expect("yesterday");
    let tomorrow = today.tomorrow().expect("tomorrow");
    let later = tomorrow.tomorrow().expect("day after tomorrow");
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("alpha.md"),
        &format!(
            "- [ ] overdue task 📅 {yesterday}\n\
                 - [x] done task 📅 {yesterday}\n\
                 - [ ] today task 📅 {today} project: app\n"
        ),
    );
    write(
        &temp.path().join("folder/beta.md"),
        &format!(
            "- [ ] tomorrow task 📅 {tomorrow}\n\
                 - [ ] later task 📅 {later}\n\
                 - [ ] no due task\n\
                 - [-] cancelled task 📅 {today}\n"
        ),
    );
    (
        temp,
        today.to_string(),
        tomorrow.to_string(),
        later.to_string(),
    )
}

fn open_tasks_flat(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-g", cx);
    })
    .expect("open by due");
    cx.run_until_parked();
}

/// Open the Projects list tab.
fn open_project_pane(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-b", cx);
    })
    .expect("open projects");
    cx.run_until_parked();
}

/// Open one project's hub as a tab, whatever the list order.
fn open_hub(handle: AnyWindowHandle, shell: &Entity<Shell>, folder: &str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_project_folder(folder, window, cx)
        });
    })
    .expect("open hub");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("frame");
}

/// Write `.ksic/projects.json`.
fn write_registry(vault: &Path, json: &str) {
    write(&vault.join(".ksic/projects.json"), json);
}

/// Set a file's modified time to `seconds` before now.
fn age(path: &Path, seconds: u64) {
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds);
    fs::File::options()
        .write(true)
        .open(path)
        .expect("open")
        .set_modified(when)
        .expect("mtime");
}

/// A registered project with a linked repo and tasks, a detected repository, and a
/// registry entry whose folder is gone. `Projects/Sic` was edited last.
fn project_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    init_repo(&temp.path().join("repo"));
    write_registry(
        temp.path(),
        r#"{ "projects": [
            { "path": "Projects/Sic", "repo": "repo", "description": "Compiler work" },
            { "path": "Projects/Gone" }
        ] }"#,
    );
    write(
        &temp.path().join("Projects/Sic/alpha.md"),
        "- [ ] model task 📅 2026-12-01\n- [x] old task\n- [-] cancelled task\n",
    );
    write(
        &temp.path().join("Projects/Sic/README.md"),
        "# Sic readme\n",
    );
    write(
        &temp.path().join("Projects/Sic/notes/parser.md"),
        "# Parser\n",
    );
    write(&temp.path().join("plain.md"), "# Plain\n");
    age(&temp.path().join("Projects/Sic/README.md"), 400);
    age(&temp.path().join("Projects/Sic/notes/parser.md"), 300);
    age(&temp.path().join("Projects/Sic/alpha.md"), 200);
    age(&temp.path().join("repo/README.md"), 100_000);
    temp
}

/// Two projects and four events: two linked to Sic, one to Zeta, one past.
fn project_event_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write_registry(
        temp.path(),
        r#"{ "projects": [ { "path": "Projects/Sic" }, { "path": "Projects/Zeta" } ] }"#,
    );
    write(&temp.path().join("Projects/Sic/alpha.md"), "# Alpha\n");
    write(&temp.path().join("Projects/Zeta/zeta.md"), "# Zeta\n");
    let today = jiff::ZonedDateTime::now().date();
    let yesterday = today.yesterday().expect("yesterday");
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:note\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Lecture\r\n\
             X-SIC-LINK:Projects/Sic/alpha.md\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:folder\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Project day\r\n\
             X-SIC-LINK:Projects/Sic\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:other\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Elsewhere\r\n\
             X-SIC-LINK:Projects/Zeta\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:past\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{past}\r\nSUMMARY:Past\r\n\
             X-SIC-LINK:Projects/Sic/alpha.md\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
            past = yesterday.strftime("%Y%m%d"),
        ),
    );
    temp
}

/// The marker files M10 wrote: ordinary notes now, and no project without a registry
/// entry or a `.git`.
fn typed_project_note_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("Projects/Zed/_project.md"),
        "---\nrepo: repo\n---\n- [ ] legacy task\n",
    );
    write(
        &temp.path().join("Old/alpha.md"),
        "---\ntype: project\nrepos: [repo]\n---\n- [ ] typed task\n",
    );
    temp
}

fn calendar_fixture() -> (TempDir, jiff::civil::Date, jiff::civil::Date) {
    let today = jiff::ZonedDateTime::now().date();
    let tomorrow = today.tomorrow().expect("tomorrow");
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:all-day\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Release day\r\nEND:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:timed\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{today}T090000\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:focus\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{today}T150000\r\nSUMMARY:Focus block\r\nEND:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:cancelled\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{today}T100000\r\nSTATUS:CANCELLED\r\nSUMMARY:Hidden\r\n\
                 END:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:recurring\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{tomorrow}T120000\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Weekly\r\n\
                 END:VEVENT\r\nEND:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
            tomorrow = tomorrow.strftime("%Y%m%d"),
        ),
    );
    (temp, today, tomorrow)
}

fn open_calendar(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-c", cx);
    })
    .expect("open calendar");
    cx.run_until_parked();
}

/// Two open tasks and one done task due today, one open tomorrow, plus two
/// events today.
fn calendar_task_fixture() -> (TempDir, jiff::civil::Date) {
    let today = jiff::ZonedDateTime::now().date();
    let tomorrow = today.tomorrow().expect("tomorrow");
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("tasks.md"),
        &format!(
            "- [ ] today task 📅 {today}\n- [ ] second task 📅 {today}\n\
             - [x] done task 📅 {today}\n- [ ] tomorrow task 📅 {tomorrow}\n"
        ),
    );
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:all-day\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Release day\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:timed\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:{today}T090000\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
        ),
    );
    (temp, today)
}

/// `alpha.md` opens first; one event today links to `target.md`.
fn event_link_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    write(&temp.path().join("target.md"), "# Target\n");
    let today = jiff::ZonedDateTime::now().date();
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:link\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Linked\r\n\
             X-SIC-LINK:target.md\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
        ),
    );
    temp
}

// --- editor hardening (M8-016) ---

// --- calendar hardening (M8-016) ---

// --- projects hardening (M8-016) ---

/// One project task per folder, so a wrong task index opens the wrong file.
fn split_project_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write_registry(
        temp.path(),
        r#"{ "projects": [ { "path": "Projects/Sic" }, { "path": "Projects/Zed" } ] }"#,
    );
    write(
        &temp.path().join("Projects/Sic/sic.md"),
        "- [ ] model task\n",
    );
    write(&temp.path().join("Projects/Zed/zed.md"), "- [ ] zed task\n");
    temp
}

// --- palette and content hardening (M8-016) ---

// --- chrome hardening (M8-016) ---

// --- nav hardening (M8-016) ---

// --- editor focus hardening follow-up (M8-016) ---

// --- shell hardening (M8-016) ---

/// A vault with three notes plus the plumbing ksic keeps in it: the event store and
/// its own state folder, both holding a Markdown file that must never surface.
fn plumbing_fixture() -> TempDir {
    let temp = fixture_vault();
    write(
        &temp.path().join("calendar/event.ics"),
        "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n",
    );
    write(
        &temp.path().join("calendar/stray.md"),
        "# Stray\n\nplumbingneedle\n",
    );
    write(&temp.path().join(".ksic/state.md"), "plumbingneedle\n");
    write(&temp.path().join(".ksic/workspace.json"), "{}");
    temp
}

/// A shell over `vault` with throwaway app directories, so its `.ksic/` files load.
fn open_shell_with_app_paths(
    vault: &Path,
    config: &Path,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    let app = AppPaths::from_dirs(
        config.to_path_buf(),
        config.join("data"),
        config.join("state"),
    );
    open_shell_with_paths(
        Some(vault.to_path_buf()),
        ShellPaths {
            app: Some(app),
            ..Default::default()
        },
        cx,
    )
}

mod calendar_tab;
mod capture;
mod chrome;
mod drawing_tab;
mod garden_perf;
mod garden_tab;
mod home;
mod links;
mod math;
mod note_tabs;
mod notes;
mod palette_search;
mod projects_tab;
mod tab_model;
mod tasks_view;
mod vault_tree;
mod welcome;
