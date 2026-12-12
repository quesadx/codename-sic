use super::*;
use std::fs;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::test::{ClickOptions, TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, Point, TestAppContext, size};
use tempfile::TempDir;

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
    cx.update(gpui_kit::init);
    cx.update(|cx| crate::shell::init(cx, keymap));
    let mut shell = None;
    let window = cx.open_window(size(px(800.), px(600.)), |window, cx| {
        let view = cx.new(|cx| Shell::new(vault, paths, window, cx));
        shell = Some(view.clone());
        gpui_kit::base::Root::new(view, window, cx)
    });
    (window.into(), shell.expect("the window ran its builder"))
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

#[test]
fn word_count_splits_on_whitespace() {
    let count = WordCount::new("alpha beta gamma");
    assert_eq!(count.count(), 3);
    assert_eq!(count.chars(), 16);
    let count = WordCount::new("héllo wörld");
    assert_eq!(count.count(), 2);
    assert_eq!(count.chars(), 11, "characters, not bytes");
    let count = WordCount::new("  \n\t ");
    assert_eq!(count.count(), 0);
    assert_eq!(count.chars(), 5);
    assert_eq!(WordCount::new("").chars(), 0);
}

#[test]
fn count_labels_pluralize_zero_one_and_many() {
    assert_eq!(count_label(0, "char"), "0 chars");
    assert_eq!(count_label(1, "char"), "1 char");
    assert_eq!(count_label(2, "char"), "2 chars");
}

#[test]
fn due_groups_open_tasks_by_due_date() {
    let today = jiff::civil::date(2026, 11, 25);
    let tasks = vec![
        task_record("alpha.md", "todo", "overdue task", Some("2026-11-20"), 0),
        task_record("alpha.md", "done", "done task", Some("2026-11-20"), 10),
        task_record("alpha.md", "todo", "today task", Some("2026-11-25"), 20),
        task_record("beta.md", "todo", "tomorrow task", Some("2026-11-26"), 0),
        task_record("beta.md", "todo", "later task", Some("2026-11-30"), 10),
        task_record(
            "beta.md",
            "cancelled",
            "cancelled task",
            Some("2026-11-27"),
            20,
        ),
        task_record("gamma.md", "todo", "no due task", None, 0),
    ];

    let groups = due_groups(&tasks, today);
    let summary: Vec<_> = groups
        .iter()
        .map(|group| (group.id.as_str(), group.label.as_str(), group.tasks.clone()))
        .collect();
    assert_eq!(
        summary,
        [
            ("overdue", "Overdue", vec![0]),
            ("today", "Today", vec![2]),
            ("tomorrow", "Tomorrow", vec![3]),
            ("2026-11-30", "Mon 30 Nov", vec![4]),
            ("no-due", "No due date", vec![6]),
        ]
    );
}

#[test]
fn sidebar_task_detail_names_the_axis_the_group_does_not() {
    let mut task = task_record("folder/alpha.md", "todo", "task", Some("2026-11-20"), 0);

    assert_eq!(sidebar_task_detail(&task, true, "Inbox.md"), "20 Nov");
    assert_eq!(sidebar_task_detail(&task, false, "Inbox.md"), "alpha");

    task.due = None;
    task.scheduled = Some("2026-11-21".to_owned());
    assert_eq!(sidebar_task_detail(&task, true, "Inbox.md"), "sched 21 Nov");

    task.scheduled = None;
    task.priority = Some("high".to_owned());
    assert_eq!(sidebar_task_detail(&task, true, "Inbox.md"), "high");
}

#[test]
fn tree_rows_put_folders_first_and_hide_collapsed_notes() {
    let folders = vec!["a".to_owned(), "a/b".to_owned(), "z".to_owned()];
    let notes = vec![
        "a/b/one.md".to_owned(),
        "a/two.md".to_owned(),
        "root.md".to_owned(),
        "z/three.md".to_owned(),
    ];
    let mut collapsed = BTreeSet::new();

    let rows = tree_rows(&folders, &notes, &collapsed, &BTreeMap::new());
    let shape: Vec<String> = rows
        .iter()
        .map(|row| match row {
            TreeRow::Folder { path, depth, .. } | TreeRow::Note { path, depth, .. } => {
                format!("{}{path}", "  ".repeat(*depth))
            }
        })
        .collect();
    assert_eq!(
        shape,
        [
            "a",
            "  a/b",
            "    a/b/one.md",
            "  a/two.md",
            "z",
            "  z/three.md",
            "root.md"
        ]
    );

    collapsed.insert("a".to_owned());
    let rows = tree_rows(&folders, &notes, &collapsed, &BTreeMap::new());
    let visible: Vec<usize> = rows
        .iter()
        .filter_map(|row| match row {
            TreeRow::Note { index, .. } => Some(*index),
            TreeRow::Folder { .. } => None,
        })
        .collect();
    // Folders first at the root, so `z/three.md` comes before `root.md`.
    assert_eq!(visible, [3, 2]);
}

#[test]
fn tree_rows_skip_the_project_marker_note() {
    let folders = vec!["p".to_owned()];
    let notes = vec!["p/_project.md".to_owned(), "p/note.md".to_owned()];

    let rows = tree_rows(&folders, &notes, &BTreeSet::new(), &BTreeMap::new());
    let paths: Vec<&str> = rows
        .iter()
        .filter_map(|row| match row {
            TreeRow::Note { path, .. } => Some(path.as_ref()),
            TreeRow::Folder { .. } => None,
        })
        .collect();
    assert_eq!(paths, ["p/note.md"]);
}

#[gpui_kit::test]
fn the_notes_tree_renders_only_the_rows_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    for index in 0..400 {
        write(&temp.path().join(format!("note{index:03}.md")), "# Note\n");
    }
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-0").is_some(), "first row is in view");
        assert!(
            window.try_find("note-399").is_none(),
            "a row far below the viewport is not rendered"
        );
    })
    .expect("frame");
}

#[gpui_kit::test]
fn new_note_prompt_creates_the_note_in_the_chosen_folder(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_entry_prompt(
                PaletteMode::NewNote,
                Some("folder".to_owned()),
                None,
                window,
                cx,
            );
        });
        window.render_frame(cx);
        window.input("gamma", cx);
        window.press("enter", cx);
    })
    .expect("create a note in a folder");
    cx.run_until_parked();

    assert!(temp.path().join("folder/gamma.md").is_file());
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/gamma.md".to_owned())
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-2").label(), Some("folder/gamma.md"));
    })
    .expect("tree lists the new note");
}

#[gpui_kit::test]
fn new_folder_prompt_creates_an_empty_folder_row(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_entry_prompt(PaletteMode::NewFolder, None, None, window, cx);
        });
        window.render_frame(cx);
        window.input("ideas", cx);
        window.press("enter", cx);
    })
    .expect("create a folder");
    cx.run_until_parked();

    assert!(temp.path().join("ideas").is_dir());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("folder-ideas").is_some());
    })
    .expect("tree lists the empty folder");
}

#[gpui_kit::test]
fn rename_repoints_the_open_tab_and_the_file(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.rename_entry("alpha.md", "renamed", window, cx)
        });
    })
    .expect("rename the note");
    cx.run_until_parked();

    assert!(temp.path().join("renamed.md").is_file());
    assert!(!temp.path().join("alpha.md").exists());
    assert_eq!(cx.update(|cx| tab_paths(shell.read(cx))), ["renamed.md"]);
}

#[gpui_kit::test]
fn rename_rewrites_links_and_refreshes_a_clean_tab(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "alpha");
    write(
        &temp.path().join("folder/beta.md"),
        "See [[alpha]] and [link](../alpha.md).\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("folder/beta.md".into(), OpenMode::NewTab, window, cx)
        });
    })
    .expect("open the linking note");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("alpha.md", "renamed", window, cx)
        });
    })
    .expect("rename the note");
    cx.run_until_parked();

    let expected = "See [[renamed]] and [link](../renamed.md).\n";
    assert_eq!(
        fs::read_to_string(temp.path().join("folder/beta.md")).expect("beta bytes"),
        expected
    );
    let tab_text = cx.update(|cx| {
        let shell = shell.read(cx);
        let tab = shell
            .tabs
            .iter()
            .find(|tab| tab.path == "folder/beta.md")
            .expect("beta tab");
        match &tab.body {
            NoteBody::Loaded { editor, .. } => editor.read(cx).text().to_owned(),
            other => panic!("beta tab is not loaded: {other:?}"),
        }
    });
    assert_eq!(tab_text, expected);
}

#[gpui_kit::test]
fn rename_is_refused_when_a_linking_note_is_dirty(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "alpha");
    write(&temp.path().join("beta.md"), "See [[alpha]].\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("beta.md".into(), OpenMode::NewTab, window, cx)
        });
    })
    .expect("open the linking note");
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("alpha.md", "renamed", window, cx);
            let message = shell.entry_message.as_deref().expect("refusal message");
            assert!(message.contains("save beta.md"), "{message}");
        });
    })
    .expect("rename refused");
    cx.run_until_parked();

    assert!(temp.path().join("alpha.md").is_file());
    assert!(!temp.path().join("renamed.md").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("beta.md")).expect("beta bytes"),
        "See [[alpha]].\n"
    );
}

#[gpui_kit::test]
fn rename_is_refused_when_a_dirty_buffer_holds_the_only_link(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "alpha");
    write(&temp.path().join("beta.md"), "Beta body\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("beta.md".into(), OpenMode::NewTab, window, cx)
        });
    })
    .expect("open the note");
    cx.run_until_parked();
    append_to_editor(handle, "[[alpha]]", cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("alpha.md", "renamed", window, cx);
            let message = shell.entry_message.as_deref().expect("refusal message");
            assert!(message.contains("save beta.md"), "{message}");
        });
    })
    .expect("rename refused");

    assert!(temp.path().join("alpha.md").is_file());
}

#[gpui_kit::test]
fn folder_rename_rewrites_path_links_and_leaves_still_valid_stems(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("course/index.md"),
        "[[course/notes]] [[notes]]\n",
    );
    write(&temp.path().join("course/notes.md"), "notes");
    write(&temp.path().join("other/notes.md"), "other");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.rename_entry("course", "semester", window, cx)
        });
    })
    .expect("rename the folder");
    cx.run_until_parked();

    assert!(temp.path().join("semester/notes.md").is_file());
    assert!(!temp.path().join("course").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("semester/index.md")).expect("index bytes"),
        "[[semester/notes]] [[semester/notes]]\n"
    );
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["semester/index.md"]
    );
}

#[gpui_kit::test]
fn move_rewrites_links_to_the_new_path(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("course/index.md"),
        "[[course/notes.md]] [a](notes.md)\n",
    );
    write(&temp.path().join("course/notes.md"), "notes");
    write(&temp.path().join("archive/keep.md"), "archive");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("course/index.md".into(), OpenMode::NewTab, window, cx)
        });
    })
    .expect("open the course note");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.move_entry("course", "archive", window, cx)
        });
    })
    .expect("move the folder");
    cx.run_until_parked();

    assert!(temp.path().join("archive/course/notes.md").is_file());
    assert_eq!(
        fs::read_to_string(temp.path().join("archive/course/index.md")).expect("index bytes"),
        "[[archive/course/notes.md]] [a](notes.md)\n"
    );
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["archive/keep.md", "archive/course/index.md"]
    );
}

#[gpui_kit::test]
fn trash_moves_the_note_into_the_bin_and_closes_its_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.trash_entry("alpha.md", window, cx);
            let notice = shell.notes_notice.clone().expect("trash notice");
            assert!(
                notice.message.contains("Moved alpha.md"),
                "{}",
                notice.message
            );
            assert_eq!(notice.tone, NoticeTone::Info);
        });
    })
    .expect("trash the note");
    cx.run_until_parked();

    assert!(!temp.path().join("alpha.md").exists());
    assert!(temp.path().join(".trash/alpha.md").is_file());
    assert!(cx.update(|cx| tab_paths(shell.read(cx)).is_empty()));
}

#[gpui_kit::test]
fn trash_notice_renders_as_a_bottom_right_toast_when_the_tree_is_empty(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("only.md"), "body");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.trash_entry("only.md", window, cx));
        window.render_frame(cx);
        let notice = window.find("notice-toast");
        assert!(
            notice
                .label()
                .is_some_and(|label| label.contains("Moved only.md")),
            "{notice:?}"
        );
        let bounds = notice.bounds();
        assert!(bounds.origin.x > px(400.), "{bounds:?}");
        assert!(bounds.origin.y > px(500.), "{bounds:?}");
    })
    .expect("trash the last note");
}

#[gpui_kit::test]
fn trash_refuses_a_note_with_unsaved_changes(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.trash_entry("alpha.md", window, cx));
    })
    .expect("refuse to trash a dirty note");
    cx.run_until_parked();

    assert!(temp.path().join("alpha.md").is_file());
    let notice = cx
        .update(|cx| shell.read(cx).notes_notice.clone())
        .expect("refusal notice");
    assert!(notice.message.contains("Unsaved"), "{}", notice.message);
    assert_eq!(notice.tone, NoticeTone::Danger);

    // Refusals stay visible: no dismiss timer runs in the background.
    cx.executor().advance_clock(NOTICE_DURATION * 2);
    assert!(cx.update(|cx| shell.read(cx).notes_notice.is_some()));
}

#[gpui_kit::test]
fn info_notice_hides_after_its_time_bar_runs_out(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.trash_entry("alpha.md", window, cx));
    })
    .expect("trash the note");
    assert!(cx.update(|cx| shell.read(cx).notes_notice.is_some()));

    cx.executor()
        .advance_clock(NOTICE_DURATION + Duration::from_millis(1));
    cx.run_until_parked();
    assert!(cx.update(|cx| shell.read(cx).notes_notice.is_none()));
}

#[gpui_kit::test]
fn the_menu_bar_slides_out_from_behind_its_trigger(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.run_until_parked();

    let (closed, rem_size) = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window.try_find("menu-file").is_none(),
                "the strip starts hidden"
            );
            let trigger = window.find("menu-bar-toggle");
            assert_eq!(trigger.expanded(), Some(false));
            (trigger.bounds(), f32::from(window.rem_size()))
        })
        .expect("render the closed bar");

    let opening = cx
        .update_window(handle, |_, window, cx| {
            window.click("menu-bar-toggle", cx);
            window.render_frame(cx);
            assert_eq!(window.find("menu-bar-toggle").expanded(), Some(true));
            window.find("menu-bar-cells").bounds().origin.x
        })
        .expect("reveal the menu bar");
    cx.executor().advance_clock(motion::ENTER * 4);
    let settled = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("menu-bar-toggle").bounds(), closed);
            assert_eq!(
                window.find("menu-file").bounds().left(),
                closed.right(),
                "the strip starts at the trigger's trailing edge"
            );
            window.find("menu-bar-cells").bounds().origin.x
        })
        .expect("settle the menu bar");

    assert!(
        opening < settled,
        "the strip enters from behind the trigger: {opening:?} then {settled:?}"
    );
    let travel = f32::from(settled - opening);
    let expected = super::top_bar::MENU_STRIP_REMS * rem_size;
    assert!(
        (travel - expected).abs() < 0.5,
        "the strip sweeps its own width: {travel} px, expected {expected} px"
    );
}

#[gpui_kit::test]
fn the_file_menu_settles_down_from_above(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    let opening = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("menu-file", cx);
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("open the File menu");
    cx.executor().advance_clock(motion::ENTER * 4);
    let settled = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("settle the File menu");

    assert!(
        opening < settled,
        "the menu enters from above: {opening:?} then {settled:?}"
    );
    let drop = f32::from(settled - opening);
    assert!(
        (drop - 8.0).abs() < 0.5,
        "the menu settles 0.5rem: {opening:?} then {settled:?}"
    );
}

#[gpui_kit::test]
fn reduced_motion_opens_the_file_menu_settled(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    let opening = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("menu-file", cx);
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("open the File menu");
    cx.executor().advance_clock(motion::ENTER * 4);
    let settled = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("redraw the File menu");

    assert_eq!(opening, settled);
}

#[gpui_kit::test]
fn the_top_menu_cells_snap_to_the_bar(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let bar = window.find("top-bar").bounds();
        let trigger = window.find("menu-bar-toggle").bounds();
        let file = window.find("menu-file").bounds();
        let view = window.find("menu-view").bounds();
        let settings = window.find("menu-settings").bounds();

        for (name, cell) in [("File", file), ("View", view), ("Settings", settings)] {
            assert_eq!(cell.top(), bar.top(), "{name} starts at the bar's top edge");
            assert_eq!(
                cell.size.height,
                bar.size.height - px(1.),
                "{name} fills the bar down to its bottom hairline"
            );
        }
        assert_eq!(
            trigger.left(),
            bar.left(),
            "the trigger sits flush with the rail below"
        );
        assert_eq!(file.left(), trigger.right(), "File follows the trigger");
        assert_eq!(file.right(), view.left(), "File and View abut");
        assert_eq!(view.right(), settings.left(), "View and Settings abut");

        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("top-menu").bounds().left(),
            view.left(),
            "the panel hangs from its cell"
        );
    })
    .expect("render the top bar");
}

#[gpui_kit::test]
fn new_project_prompt_creates_a_project_folder(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_entry_prompt(PaletteMode::NewProject, None, None, window, cx);
        });
        window.render_frame(cx);
        window.input("Atlas", cx);
        window.press("enter", cx);
    })
    .expect("create a project");
    cx.run_until_parked();

    let path = temp.path().join("Projects/Atlas/_project.md");
    assert_eq!(fs::read_to_string(&path).expect("marker note"), "# Atlas\n");
    assert!(temp.path().join("Projects/Atlas").is_dir());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).project_open.as_deref(),
            Some("Projects/Atlas/_project.md")
        );
        assert!(shell.read(cx).showing_view);
        assert_eq!(window.find("project-title").label(), Some("Atlas"));
    })
    .expect("project page");
}

#[gpui_kit::test]
fn the_calendar_is_a_tab_that_survives_note_switches(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-title").is_some());
        assert!(window.try_find("tab-close:view").is_some());
        // The note tab hides the calendar; its own tab stays in the strip.
        window.click(0usize, cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-title").is_none());
        assert!(window.try_find("tab-close:view").is_some());
        // Clicking the calendar tab brings it back.
        window.click(1usize, cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-title").is_some());
    })
    .expect("switch between note and calendar tabs");

    assert!(cx.update(|cx| shell.read(cx).calendar.is_some()));
    assert!(cx.update(|cx| shell.read(cx).showing_view));
}

#[gpui_kit::test]
fn lenses_never_change_the_calendar_surface(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    for pane in [
        SidebarPane::Notes,
        SidebarPane::Tasks,
        SidebarPane::Projects,
        SidebarPane::Links,
    ] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            shell.update(cx, |shell, cx| shell.select_pane(pane, window, cx));
            window.render_frame(cx);
            assert!(
                window.try_find("calendar-title").is_some(),
                "{pane:?} hid the calendar"
            );
            assert!(
                window.try_find("tab-close:view").is_some(),
                "{pane:?} dropped the view tab"
            );
            assert_eq!(window.find(pane.tab_id()).selected(), Some(true));
            assert_eq!(shell.read(cx).pane, pane);
            assert!(shell.read(cx).is_dashboard_open(), "{pane:?} closed it");
            assert_eq!(
                active_path(shell.read(cx)).as_deref(),
                Some("note.md"),
                "{pane:?} replaced the note"
            );
        })
        .expect("lens switch");
        cx.run_until_parked();
    }

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).pane, SidebarPane::Notes);
        assert!(
            shell.read(cx).is_dashboard_open(),
            "Escape closed the calendar"
        );
        assert!(window.try_find("calendar-title").is_some());

        window.press("ctrl-shift-c", cx);
        window.render_frame(cx);
        assert!(
            !shell.read(cx).is_dashboard_open(),
            "ctrl-shift-c must close it"
        );
        assert!(window.try_find("calendar-title").is_none());
    })
    .expect("escape and close");
}

#[gpui_kit::test]
fn theme_is_dark_with_the_single_accent(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::init(cx, app_runtime::Theme::Dark);

        let theme = Theme::global(cx);
        assert_eq!(theme.mode, ThemeMode::Dark);
        assert_eq!(theme.colors.ring, crate::theme::accent(theme));
        assert_eq!(theme.colors.caret, crate::theme::accent(theme));
        assert_eq!(theme.radius, px(0.));
        assert_eq!(theme.radius_lg, px(0.));
    });
}

#[gpui_kit::test]
fn light_theme_keeps_the_single_accent(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::init(cx, app_runtime::Theme::Light);

        let theme = Theme::global(cx);
        assert_eq!(theme.mode, ThemeMode::Light);
        assert_eq!(theme.colors.ring, crate::theme::accent(theme));
        assert_eq!(theme.colors.caret, crate::theme::accent(theme));
        assert_eq!(theme.radius, px(0.));
        assert_eq!(theme.radius_lg, px(0.));
    });
}

#[gpui_kit::test]
fn shell_renders_its_regions_and_empty_state(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        // Nothing to browse: the no-vault state owns the window; the rail and
        // sidebar wait for a vault.
        assert!(window.try_find("sidebar").is_none());
        assert!(window.try_find("sidebar-rail").is_none());
        assert!(window.try_find("sidebar-empty").is_none());
        assert_eq!(window.find("content").label(), Some("No vault open"));
        assert_eq!(window.find("status-vault").label(), Some("No vault open"));
        // First-run setup owns its own window; a shell without a vault still
        // keeps the File menu's way in.
        assert!(window.try_find("onboarding-name").is_none());
        assert!(window.try_find("content-choose-vault").is_some());
    })
    .expect("render shell");
}

#[gpui_kit::test]
fn tab_strip_and_status_bar_span_their_regions(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
        window.render_frame(cx);

        let strip = window.find("tab-strip").bounds();
        let mode = window.find("note-mode").bounds();
        assert_eq!(mode.right(), strip.right(), "the tab bar fills the strip");
        // The kit sizes a Tab at 32px whatever the rem size; a rem-sized strip
        // leaves bands of bar above and below the tab at any other zoom.
        assert_eq!(
            strip.size.height,
            px(32.),
            "the strip matches the kit's tab height"
        );
        assert_eq!(
            mode.size.height, strip.size.height,
            "the mode toggle fills the strip"
        );

        let status = window.find("status").bounds();
        let vault = window.find("status-vault").bounds();
        assert_eq!(
            vault.size.height, status.size.height,
            "the status cells fill the bar"
        );
        let chars = window.find("status-chars").bounds();
        assert!(
            chars.origin.x > vault.right(),
            "the char count rides with the right-hand editor facts"
        );
    })
    .expect("render chrome");
}

#[gpui_kit::test]
fn empty_tab_strip_hides_the_tab_menu(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("more").is_some(),
            "the strip has a tab menu while a tab is open"
        );
        window.press("ctrl-w", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("more").is_none(),
            "an empty strip has no tab menu"
        );
    })
    .expect("close the last tab");
}

#[gpui_kit::test]
fn note_editors_hide_the_block_drag_grip(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (_, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        assert!(
            !active_editor(shell.read(cx)).read(cx).grip_visible(),
            "ksic hides the gutter grip on every note editor"
        );
    });
}

#[gpui_kit::test]
fn the_focused_caret_blinks(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let editor = cx.update(|cx| active_editor(shell.read(cx)));

    cx.update_window(handle, |_, window, cx| {
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        window.render_frame(cx);
    })
    .expect("focus the note editor");
    assert!(cx.update(|cx| editor.read(cx).cursor_visible()));

    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(!cx.update(|cx| editor.read(cx).cursor_visible()));

    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(cx.update(|cx| editor.read(cx).cursor_visible()));

    // Blur and refocus without moving the caret: the blink restarts.
    cx.update_window(handle, |_, window, cx| {
        let shell_focus = shell.read(cx).focus.clone();
        window.focus(&shell_focus, cx);
        window.render_frame(cx);
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        window.render_frame(cx);
    })
    .expect("refocus the note editor");
    assert!(cx.update(|cx| editor.read(cx).cursor_visible()));
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(!cx.update(|cx| editor.read(cx).cursor_visible()));
}

#[gpui_kit::test]
fn first_tab_merges_with_the_pane_seam(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let seam = window.find("tab-seam").bounds();
        let strip = window.find("tab-strip").bounds();
        assert_eq!(seam.left(), strip.left());
        assert_eq!(seam.size.height, strip.size.height);

        // Open the second note in a tab: only the first note tab meets the seam.
        window.press("home", cx);
        window.press("ctrl-shift-enter", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("tab-seam").is_none(),
            "a tab after the first has a strip edge, not a pane seam"
        );
    })
    .expect("render tab seam");
}

#[gpui_kit::test]
fn lists_a_temp_vault_sorted(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        let labels: Vec<String> = (0..3)
            .map(|index| {
                window
                    .find(format!("note-{index}"))
                    .label()
                    .expect("note row label")
                    .to_owned()
            })
            .collect();
        assert_eq!(labels, ["alpha.md", "folder/beta.md", "zeta.md"]);
        assert_eq!(window.find("note-0").selected(), Some(true));

        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.starts_with("3 notes"), "status was {status:?}");
        let name = temp.path().file_name().expect("vault name");
        assert_eq!(
            window.find("vault-name").label(),
            name.to_str(),
            "the vault name lives at the right end of the top bar"
        );
    })
    .expect("render vault list");
}

#[gpui_kit::test]
fn selection_moves_with_keys_and_clicks(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        window.press("up", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));
        assert_eq!(window.find("note-0").selected(), Some(false));

        window.press("end", cx);
        assert_eq!(window.find("note-2").selected(), Some(true));

        window.press("down", cx);
        assert_eq!(window.find("note-2").selected(), Some(true));

        window.press("home", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));

        window.press("up", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));

        window.click("note-0", cx);
        assert_eq!(window.find("note-0").selected(), Some(true));
    })
    .expect("move selection");
}

#[gpui_kit::test]
fn empty_vault_has_no_selection(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("empty vault");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(window.find("sidebar-empty").label(), Some("No notes yet"));
        assert!(window.try_find("note-0").is_none());
        // The empty pane carries its next step, like the other panes.
        assert!(window.try_find("empty-new-note").is_some());
        assert!(window.try_find("empty-new-folder").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("0 notes"), "status was {status:?}");
    })
    .expect("render empty vault");
}

#[gpui_kit::test]
fn missing_vault_shows_an_error_and_stays_usable(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp dir");
    let missing = temp.path().join("missing");
    let (handle, _) = open_shell(Some(missing), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        let error = window.find("sidebar-error");
        let error = error.label().expect("error label");
        assert!(
            error.contains("vault does not exist"),
            "error was {error:?}"
        );
        assert_eq!(window.find("status-vault").label(), Some("No vault open"));
        assert_eq!(window.find("content").label(), Some("No vault open"));
        window.press("down", cx);
    })
    .expect("render missing vault");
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
    shell.tabs.iter().map(|tab| tab.path.clone()).collect()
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

#[gpui_kit::test]
fn selecting_a_note_loads_text_hash_and_counts(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let (path, content) = cx.update(|cx| loaded_note(shell.read(cx)));
    assert_eq!(path, "alpha.md");
    assert_eq!(content.text, "# Alpha\n\n- one\n- two");
    assert_eq!(
        content,
        Vault::open(temp.path())
            .expect("open fixture")
            .read_note("alpha.md")
            .expect("read fixture")
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("note-editor").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("20 chars"),
            "the char count rides in the right group"
        );
    })
    .expect("render note");
}

#[gpui_kit::test]
fn the_char_count_belongs_to_the_notes_pane(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("status-chars").is_some());
    })
    .expect("notes status");
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).pane, SidebarPane::Calendar);
        assert!(
            shell.read(cx).active_tab().is_some(),
            "the note tab stays open behind the calendar"
        );
        assert!(
            window.try_find("status-chars").is_none(),
            "the calendar owns the bar"
        );
    })
    .expect("calendar status");
}

#[gpui_kit::test]
fn word_count_follows_edits_and_undo(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
    })
    .expect("initial counts");

    append_to_editor(handle, " more", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("7 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("25 chars"),
            "the char count follows the edit"
        );
        assert!(tab_dirty(window, shell.read(cx), cx));
        window.press("ctrl-z", cx);
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("20 chars"),
            "undo restores the char count"
        );
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("edit and undo");
}

#[gpui_kit::test]
fn deleting_typed_text_clears_the_dirty_state(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    append_to_editor(handle, "x", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(tab_dirty(window, shell.read(cx), cx));

        window.press("backspace", cx);
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
    })
    .expect("type and delete");
}

#[gpui_kit::test]
fn switching_notes_replaces_text_and_hash(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let first = cx.update(|cx| loaded_note(shell.read(cx)));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("up", cx);
        window.press("enter", cx);
    })
    .expect("open selected note");
    cx.run_until_parked();

    let (path, content) = cx.update(|cx| loaded_note(shell.read(cx)));
    assert_eq!(path, "folder/beta.md");
    assert_eq!(content.text, "Beta body\n");
    assert_ne!(content.hash, first.1.hash);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert!(window.try_find("note-editor").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("2 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("10 chars"),
            "the char count follows the switched note"
        );
    })
    .expect("render switched note");
}

#[gpui_kit::test]
fn switching_notes_paints_the_new_note_without_a_loading_frame(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("up", cx);
        window.press("enter", cx);
        // No `run_until_parked`: the very next frame must already be the new note.
        window.render_frame(cx);

        assert!(
            window.try_find("note-loading").is_none(),
            "the switch showed the loading state"
        );
        assert!(window.try_find("note-editor").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("2 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("10 chars"),
            "the char count paints with the new note"
        );
        assert!(window.try_find("status-caret").is_some());
    })
    .expect("render switched note");

    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn plain_opens_replace_and_activate_without_duplicating(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("open beta");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["folder/beta.md"]
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("open alpha");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| tab_paths(shell.read(cx))), ["alpha.md"]);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("reopen beta");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["folder/beta.md"]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn ctrl_click_opens_a_tab_and_keeps_a_dirty_background_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_with_modifiers(
            "note-1",
            Modifiers {
                control: true,
                ..Default::default()
            },
            cx,
        );
    })
    .expect("ctrl-click beta");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md", "folder/beta.md"]
    );

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("activate alpha");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("tab-dirty:folder/beta.md").is_some());
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert!(editor_value(shell.read(cx), cx).ends_with('!'));
    })
    .expect("return to the dirty tab");
}

#[gpui_kit::test]
fn ctrl_shift_enter_opens_the_selected_note_in_a_new_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("home", cx);
        window.press("ctrl-shift-enter", cx);
    })
    .expect("new tab from sidebar");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md", "folder/beta.md"]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn ctrl_w_and_ctrl_tab_work_from_the_editor(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("home", cx);
        window.press("ctrl-shift-enter", cx);
        window.render_frame(cx);
        // The editor owns focus now; the app bindings still resolve.
        window.press("ctrl-tab", cx);
    })
    .expect("cycle backward from the editor");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-tab", cx);
    })
    .expect("cycle forward from the editor");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-w", cx);
    })
    .expect("close the active tab");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md".to_owned()]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );
}

#[gpui_kit::test]
fn ctrl_shift_enter_opens_a_quick_switcher_row_in_a_new_tab(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("another", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-enter", cx))
        .expect("new tab from search");
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md", "folder/beta.md"]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn dirty_replace_cancel_and_discard_keep_their_contract(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let on_disk = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        window.click("replace-cancel", cx);
        window.render_frame(cx);
    })
    .expect("cancel replace");
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );
    assert!(cx.update(|cx| shell.read(cx).pending_replace.is_none()));
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        window.click("replace-discard", cx);
    })
    .expect("discard replace");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 1);
}

#[gpui_kit::test]
fn replace_prompt_is_modal_and_escape_cancels(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    cx.update(|cx| {
        shell.update(cx, |shell, _| {
            shell.active_tab_mut().expect("active tab").message = Some("stale".to_owned());
        });
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
        assert!(
            window.try_find("note-message").is_none(),
            "the prompt replaces the previous message"
        );

        // The dialog owns the window: a ctrl-click behind it cannot open a tab.
        window.click_with_options(
            "note-1",
            ClickOptions::new()
                // Full-width rows put the row centre under the dialog; click the
                // part the backdrop covers.
                .with_offset(point(px(6.), px(6.)))
                .with_modifiers(Modifiers {
                    control: true,
                    ..Default::default()
                }),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(tab_paths(shell.read(cx)), ["alpha.md"]);
        // The backdrop is Cancel, so the prompt is gone without opening anything.
        assert!(window.try_find("replace-prompt").is_none());

        // Reopen it and cancel with Escape.
        window.click("note-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_none());
    })
    .expect("modal replace prompt");
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.pending_replace.is_none());
        assert_eq!(tab_paths(shell), ["alpha.md"]);
        assert_eq!(active_path(shell).as_deref(), Some("alpha.md"));
    });

    // Cancelling is not a lock: the same row still opens in a new tab.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_with_modifiers(
            "note-1",
            Modifiers {
                control: true,
                ..Default::default()
            },
            cx,
        );
    })
    .expect("new tab after cancel");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(tab_paths(shell), ["alpha.md", "folder/beta.md"]);
        assert_eq!(active_path(shell).as_deref(), Some("folder/beta.md"));
    });
}

#[gpui_kit::test]
fn dirty_replace_save_conflict_keeps_the_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    write(&alpha, "changed elsewhere\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        window.click("replace-save", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_none());
        assert!(window.try_find("note-conflict").is_some());
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(editor_value(shell.read(cx), cx).ends_with('!'));
    })
    .expect("conflicted replace save");
    assert_eq!(
        fs::read_to_string(&alpha).expect("disk note"),
        "changed elsewhere\n"
    );
}

#[gpui_kit::test]
fn tab_switch_preserves_dirty_text_caret_and_mode(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    set_caret(&shell, 8, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        window.press("ctrl-shift-enter", cx);
    })
    .expect("preview then new tab");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("return to alpha");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
        assert!(tab_dirty(window, shell.read(cx), cx));
        let editor = active_editor(shell.read(cx));
        assert_eq!(editor.read(cx).cursor(), 8);
        assert!(editor.read(cx).value().ends_with('!'));

        window.press("f5", cx);
        window.press("ctrl-z", cx);
        assert!(!editor.read(cx).value().ends_with('!'));
        window.press("ctrl-y", cx);
        assert!(editor.read(cx).value().ends_with('!'));
    })
    .expect("alpha tab state");
}

#[test]
fn tab_labels_use_the_shortest_unique_name() {
    assert_eq!(
        tab_labels(&["unique.md", "folder/other.md"]),
        ["unique.md", "other.md"]
    );
    assert_eq!(
        tab_labels(&["a/note.md", "b/note.md"]),
        ["a/note.md", "b/note.md"]
    );
    // The last directory alone can still collide; fall back to the full path.
    assert_eq!(
        tab_labels(&["a/deep/note.md", "b/deep/note.md"]),
        ["a/deep/note.md", "b/deep/note.md"]
    );
}

#[gpui_kit::test]
fn closing_tabs_selects_the_right_neighbour(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    for id in ["note-1", "note-2"] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click_with_modifiers(
                id,
                Modifiers {
                    control: true,
                    ..Default::default()
                },
                cx,
            );
        })
        .expect("open extra tabs");
    }
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 3);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:ahme.md", cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "closing a background tab must not steal editor focus"
        );
    })
    .expect("close inactive tab");
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 2);
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("zeta.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:zeta.md", cx);
    })
    .expect("close active tab");
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 1);
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("Home.md".to_owned())
    );
}

#[gpui_kit::test]
fn a_late_load_cannot_populate_a_replaced_or_closed_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            // The alpha read is in flight when the tab is repointed.
            shell.start_load(0, window, cx);
            shell.tabs[0].path = "zeta.md".to_owned();
        });
    })
    .expect("repoint a loading tab");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.tabs[0].path, "zeta.md");
        assert!(
            matches!(shell.tabs[0].body, NoteBody::Loading),
            "the alpha read must not land in zeta's tab"
        );
    });

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.start_load(0, window, cx);
            shell.close_tab(0, window, cx);
        });
    })
    .expect("close a loading tab");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 0);
}

#[gpui_kit::test]
fn dirty_close_dialog_cancels_discards_and_saves(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let on_disk = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        let prompt = window.find("close-prompt");
        assert!(
            prompt.label().is_some_and(|text| text.contains("alpha.md")),
            "the dialog names the note"
        );
        let body = prompt.bounds();
        let discard = window.find("close-discard").bounds();
        let cancel = window.find("close-cancel").bounds();
        let save = window.find("close-save").bounds();
        assert_eq!(
            discard.left(),
            body.left(),
            "Discard starts at the footer's leading edge"
        );
        assert!(
            discard.right() < cancel.left(),
            "Cancel follows the destructive result"
        );
        assert!(
            cancel.right() < save.left(),
            "Save sits at the trailing edge"
        );
        assert_eq!(
            save.right(),
            body.right(),
            "the primary result ends at the footer's trailing edge"
        );
        assert_eq!(shell.read(cx).close_prompt.as_deref(), Some("alpha.md"));
        window.click("close-cancel", cx);
        window.render_frame(cx);
    })
    .expect("cancel a dirty close");
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 1);
    assert!(cx.update(|cx| shell.read(cx).close_prompt.is_none()));
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

    // Escape is Cancel: it must clear the guard so the next close works.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        assert!(window.try_find("close-prompt").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("close-prompt").is_none());
    })
    .expect("escape a dirty close");
    assert!(cx.update(|cx| shell.read(cx).close_prompt.is_none()));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("close-discard", cx);
    })
    .expect("discard a dirty close");
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 0);
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);
}

#[gpui_kit::test]
fn dirty_close_dialog_saves_and_keeps_a_conflict(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("close-save", cx);
    })
    .expect("save a dirty close");
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 0);
    assert!(
        fs::read_to_string(&alpha).expect("alpha").ends_with('!'),
        "Save writes before closing"
    );

    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "more", cx);
    write(&alpha, "changed elsewhere\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("close-save", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).close_prompt.is_none());
        assert_eq!(shell.read(cx).tabs.len(), 1, "the buffer stays open");
        assert!(window.try_find("note-conflict").is_some());
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
    })
    .expect("conflicted save on close");
    assert_eq!(
        fs::read_to_string(&alpha).expect("alpha"),
        "changed elsewhere\n"
    );
}

#[gpui_kit::test]
fn unsaved_dialog_enter_saves_the_primary_action(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        assert!(window.try_find("close-prompt").is_some());
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("enter saves");
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 0);
    assert!(
        fs::read_to_string(&alpha).expect("alpha").ends_with('!'),
        "Enter takes the primary Save action"
    );
    assert!(cx.update(|cx| shell.read(cx).close_prompt.is_none()));
}

#[gpui_kit::test]
fn quit_dialog_and_background_writes_guard_every_dirty_tab(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let original = fs::read_to_string(temp.path().join("alpha.md")).expect("alpha fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_with_modifiers(
            "note-1",
            Modifiers {
                control: true,
                ..Default::default()
            },
            cx,
        );
    })
    .expect("second tab");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).quit_prompt_open);
        assert!(window.try_find("quit-prompt").is_some());
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md"),
            "opening the dialog does not activate the dirty tab"
        );
        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
        assert!(window.try_find("quit-prompt").is_none());
    })
    .expect("quit dialog cancelled");
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );

    open_task_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("space", cx);
    })
    .expect("background toggle refused");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("alpha"),
        original
    );
}

#[gpui_kit::test]
fn closing_the_last_tab_offers_a_new_note(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-editor").is_none());
        assert!(window.try_find("content-empty").is_some());
        assert!(window.try_find("new-tab").is_none());

        window.click("content-new-note", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewNote)
        );
        window.press("escape", cx);
    })
    .expect("empty content offers a new note");
}

#[gpui_kit::test]
fn closing_a_tab_under_the_calendar_keeps_focus_out_of_the_hidden_editor(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_with_modifiers(
            "note-1",
            Modifiers {
                control: true,
                ..Default::default()
            },
            cx,
        );
    })
    .expect("open beta in a tab");
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:folder/beta.md", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).calendar.is_some(), "the dashboard stays");
        assert!(
            !active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "the hidden note must not take focus"
        );
        assert!(shell.read(cx).focus.is_focused(window));
    })
    .expect("close under the calendar");
}

#[gpui_kit::test]
fn quit_dialog_keeps_the_calendar_open(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).calendar.is_some());
        assert!(shell.read(cx).showing_view);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("quit-prompt").is_some());

        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).calendar.is_some());
        assert!(shell.read(cx).showing_view);
        assert!(!shell.read(cx).quit_prompt_open);
    })
    .expect("quit dialog over the calendar");
}

#[gpui_kit::test]
fn quit_dialog_closes_the_palette_and_cancel_returns_editor_focus(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        window.render_frame(cx);
        assert!(window.try_find("palette").is_some());
        window.press("ctrl-q", cx);
    })
    .expect("quit from the palette");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).palette.is_none());
        assert!(window.try_find("quit-prompt").is_some());
        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
    })
    .expect("cancel restores editor focus");
}

#[gpui_kit::test]
fn search_focuses_an_already_open_tab(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_with_modifiers(
            "note-1",
            Modifiers {
                control: true,
                ..Default::default()
            },
            cx,
        );
    })
    .expect("open beta tab");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 2);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("open hit");
    cx.run_until_parked();

    let (path, text, selected) = cx.update(|cx| {
        let shell = shell.read(cx);
        let editor = active_editor(shell);
        (
            active_path(shell),
            editor.read(cx).value().to_string(),
            editor.read(cx).cursor(),
        )
    });
    assert_eq!(path, Some("alpha.md".to_owned()));
    assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 2);
    let expected = text.find("needle").expect("needle offset");
    assert_eq!(selected, expected);
}

#[gpui_kit::test]
fn tab_clicks_hide_calendar_and_project_dashboards(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        assert!(!shell.read(cx).active_tab().expect("note").preview);
        window.click(0usize, cx);
        window.render_frame(cx);
    })
    .expect("tab from calendar");
    assert!(cx.update(|cx| shell.read(cx).calendar.is_some()));
    assert!(cx.update(|cx| !shell.read(cx).showing_view));

    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        window.click(0usize, cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("editor refusal")
            .to_owned();
        assert!(message.contains("Save or cancel"), "{message:?}");
    })
    .expect("tab refused during event draft");
}

#[gpui_kit::test]
fn tab_click_hides_the_project_dashboard(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open dashboard");
    assert!(cx.update(|cx| shell.read(cx).project_open.is_some()));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(0usize, cx);
        window.render_frame(cx);
    })
    .expect("tab from dashboard");
    assert!(cx.update(|cx| shell.read(cx).project_open.is_some()));
    assert!(cx.update(|cx| !shell.read(cx).showing_view));
    assert_eq!(cx.update(|cx| shell.read(cx).pane), SidebarPane::Notes);
}

#[gpui_kit::test]
fn project_dashboard_header_returns_to_the_project_list(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("project-dashboard").is_some());
        assert!(window.try_find("project-header").is_some());
        assert_eq!(window.find("project-title").label(), Some("Sic"));

        window.click("project-back", cx);
        window.render_frame(cx);
        assert!(window.try_find("project-dashboard").is_none());
        assert!(window.try_find("project-list").is_some());
    })
    .expect("back to projects");
    assert_eq!(cx.update(|cx| shell.read(cx).pane), SidebarPane::Projects);
    assert!(cx.update(|cx| shell.read(cx).project_open.is_none()));
}

#[gpui_kit::test]
fn deleted_note_shows_an_error_and_stays_usable(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    fs::remove_file(temp.path().join("alpha.md")).expect("delete note");

    // Closing the tab and opening the stale row reports the missing file.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("reopen deleted note");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        let error = window.find("note-error");
        let error = error.label().expect("error label");
        assert!(error.contains("read note"), "error was {error:?}");
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("sidebar").is_some());

        // The app still responds; opening the next note recovers.
        window.click("note-1", cx);
    })
    .expect("render deleted note error");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert!(window.try_find("note-error").is_none());
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert!(window.try_find("note-editor").is_some());
        let (_, content) = loaded_note(shell.read(cx));
        assert_eq!(content.text, "Beta body\n");
    })
    .expect("recover from deleted note");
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

#[test]
fn preview_body_hides_only_a_closed_leading_block() {
    assert_eq!(
        preview_body("---\ntitle: Hidden\n---\n\n# Body\n"),
        "\n# Body\n"
    );
    assert_eq!(
        preview_body("---\r\ntitle: Hidden\r\n---\r\n# Body\r\n"),
        "# Body\r\n"
    );
    assert_eq!(
        preview_body("---\ntitle: Hidden\n\n# Body\n"),
        "---\ntitle: Hidden\n\n# Body\n"
    );
    assert_eq!(preview_body("# Body\n\n---\n"), "# Body\n\n---\n");
    assert_eq!(preview_body("plain"), "plain");
}

#[test]
fn markdown_file_name_canonicalises_the_md_suffix() {
    assert_eq!(markdown_file_name("note"), "note.md");
    assert_eq!(markdown_file_name("note.md"), "note.md");
    assert_eq!(markdown_file_name("note.MD"), "note.md");
    assert_eq!(markdown_file_name("dir/note.Md"), "dir/note.md");
}

#[test]
fn zoom_is_clamped_and_read_from_disk() {
    assert_eq!(clamp_zoom(0.1), 0.5);
    assert_eq!(clamp_zoom(3.0), 2.0);
    assert_eq!(clamp_zoom(f32::NAN), 1.0);
    assert_eq!(clamp_zoom(1.06), 1.1);

    let temp = tempfile::tempdir().expect("temp dir");
    let path = temp.path().join("zoom");
    fs::write(&path, "1.20\n").expect("zoom file");
    assert_eq!(load_zoom(&path), 1.2);
    fs::write(&path, "nope").expect("bad zoom file");
    assert_eq!(load_zoom(&path), 1.0);
    assert_eq!(load_zoom(&temp.path().join("missing")), 1.0);
}

#[test]
fn sidebar_width_is_clamped_and_read_from_disk() {
    assert_eq!(clamp_sidebar_width(1.0), SIDEBAR_MIN_WIDTH);
    assert_eq!(clamp_sidebar_width(100.0), SIDEBAR_MAX_WIDTH);
    assert_eq!(clamp_sidebar_width(f32::NAN), SIDEBAR_WIDTH);

    let temp = tempfile::tempdir().expect("temp dir");
    let path = temp.path().join("sidebar-width");
    fs::write(&path, "20.50\n").expect("width file");
    assert_eq!(load_sidebar_width(&path), 20.5);
    fs::write(&path, "nope").expect("bad width file");
    assert_eq!(load_sidebar_width(&path), SIDEBAR_WIDTH);
    assert_eq!(
        load_sidebar_width(&temp.path().join("missing")),
        SIDEBAR_WIDTH
    );
}

#[gpui_kit::test]
fn dragging_the_sidebar_edge_resizes_and_clamps(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // A 32px rail then the default 248px sidebar: the grab band is at 276..280.
    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(278.),
                y: px(120.),
            },
            Point {
                x: px(394.),
                y: px(120.),
            },
            cx,
        );
    });
    assert_eq!(shell.read_with(cx, |shell, _| shell.sidebar_width), 22.625);

    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(392.),
                y: px(120.),
            },
            Point {
                x: px(40.),
                y: px(120.),
            },
            cx,
        );
        // The rail keeps its 32px; only the pane body clamps with the drag.
        let sidebar = window.find("sidebar").bounds();
        let rail = window.find("sidebar-rail").bounds();
        let links = window.find("tab-links").bounds();
        assert_eq!(sidebar.size.width, px(160.));
        assert_eq!(rail.size.width, px(32.));
        assert!(links.right() <= rail.right());
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.sidebar_width),
        SIDEBAR_MIN_WIDTH
    );

    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(190.),
                y: px(120.),
            },
            Point {
                x: px(700.),
                y: px(120.),
            },
            cx,
        );
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.sidebar_width),
        SIDEBAR_MAX_WIDTH
    );
}

#[gpui_kit::test]
fn the_rail_pins_the_create_actions_below_the_panes(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rail = window.find("sidebar-rail").bounds();
        let new_note = window.find("rail-new-note").bounds();
        let new_folder = window.find("rail-new-folder").bounds();
        let notes = window.find("tab-notes").bounds();
        assert_eq!(rail.size.width, px(32.));
        assert!(rail.left() <= new_note.left() && notes.right() <= rail.right());
        assert!(notes.bottom() <= new_note.top());
        assert!(new_note.bottom() <= new_folder.top());
        assert!(new_folder.bottom() <= rail.bottom());
        assert!(rail.bottom() - new_folder.bottom() <= px(1.));

        window.click("rail-new-note", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewNote)
        );
        window.press("escape", cx);
        window.render_frame(cx);

        window.click("rail-new-folder", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewFolder)
        );
    })
    .expect("rail create actions");
}

#[gpui_kit::test]
fn the_rail_toggle_collapses_and_reopens_the_sidebar(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let full = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let full = window.find("sidebar-panel").bounds().size.width;
            assert_eq!(window.find("rail-sidebar").label(), Some("Hide sidebar"));
            window.click("rail-sidebar", cx);
            window.render_frame(cx);
            assert!(!shell.read(cx).layout.sidebar);
            assert_eq!(window.find("rail-sidebar").label(), Some("Show sidebar"));
            assert!(window.try_find("sidebar-rail").is_some());
            full
        })
        .expect("hide the sidebar from the rail");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let width = window.find("sidebar-panel").bounds().size.width;
        assert!(
            width > px(0.) && width < full,
            "the sidebar gives its width away over time: {width:?} of {full:?}"
        );
    })
    .expect("collapse frame");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("sidebar-panel").is_none());
        // A pane cell reopens the panel instead of leaving the rail dead.
        window.click("tab-notes", cx);
        window.render_frame(cx);
        assert!(window.try_find("sidebar").is_some());
    })
    .expect("settle the collapse and reopen from a pane");

    cx.executor().advance_clock(motion::ENTER * 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("sidebar-panel").bounds().size.width, full);
        assert_eq!(window.find("rail-sidebar").label(), Some("Hide sidebar"));
    })
    .expect("settle the reveal");
}

#[gpui_kit::test]
fn the_rail_opens_the_garden(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-garden", cx);
    })
    .expect("garden rail cell");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-garden").selected(), Some(true));
        assert_eq!(window.find("tab-notes").selected(), Some(false));
        assert_eq!(shell.read(cx).pane, SidebarPane::Garden);
        assert!(shell.read(cx).is_dashboard_open());
        assert!(window.try_find("garden-loading").is_some() || window.try_find("garden").is_some());
    })
    .expect("garden open");
}

#[gpui_kit::test]
fn dragging_the_right_sided_sidebar_edge_resizes(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update(|cx| shell.update(cx, |shell, cx| shell.toggle_sidebar_side(cx)));

    // An 800px window puts the 32px rail at 768..800, the right sidebar at
    // 518..768 and its grab band at 518..523.
    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(520.),
                y: px(120.),
            },
            Point {
                x: px(400.),
                y: px(120.),
            },
            cx,
        );
    });
    assert_eq!(shell.read_with(cx, |shell, _| shell.sidebar_width), 25.0);

    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(368.),
                y: px(120.),
            },
            Point {
                x: px(780.),
                y: px(120.),
            },
            cx,
        );
        assert_eq!(window.find("sidebar").bounds().size.width, px(160.));
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.sidebar_width),
        SIDEBAR_MIN_WIDTH
    );
}

#[test]
fn file_urls_encode_spaces_and_windows_drive_letters() {
    assert_eq!(
        file_url(Path::new("/home/a b/settings.json")),
        "file:///home/a%20b/settings.json"
    );
    assert_eq!(
        file_url(Path::new(r"C:\Users\A B\x.json")),
        "file:///C:/Users/A%20B/x.json"
    );
}

#[gpui_kit::test]
fn palette_ranks_hme_and_enter_selects_the_note(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));

        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_some());
        window.input("hme", cx);
    })
    .expect("type query");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Home.md", "ahme.md"]);
    })
    .expect("rank notes");

    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("confirm note");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("palette").is_none());
        assert_eq!(window.find("note-0").selected(), Some(true));
        assert_eq!(window.find("note-1").selected(), Some(false));
    })
    .expect("selected note");
}

#[gpui_kit::test]
fn quick_switcher_caps_its_rows_without_stopping_search(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    for ix in 0..120 {
        write(&temp.path().join(format!("note-{ix:03}.md")), "body");
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Notes, window, cx)
        });
    })
    .expect("open palette");
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert_eq!(ranked.len(), PALETTE_ROWS, "open shows a bounded slice");

    cx.update(|cx| shell.update(cx, |shell, cx| shell.rank_notes("119", cx)));
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert_eq!(ranked, ["note-119.md"], "ranking still sees every note");
}

#[gpui_kit::test]
fn keymap_override_replaces_the_default_and_dispatches(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let keymap = Keymap {
        bindings: [(
            "palette::OpenNotes".to_owned(),
            vec![
                "ctrl-o".to_owned(),
                "ctrl-shift-o".to_owned(),
                "f6".to_owned(),
            ],
        )]
        .into_iter()
        .collect(),
    };
    let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_none());

        window.press("ctrl-o", cx);
        assert!(window.try_find("palette").is_some());
        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());

        window.press("ctrl-shift-o", cx);
        assert!(window.try_find("palette").is_some());
        window.press("escape", cx);

        window.press("f6", cx);
        assert!(window.try_find("palette").is_some());
    })
    .expect("custom note switcher keys");
}

#[gpui_kit::test]
fn save_keymap_override_dispatches_instead_of_ctrl_s(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let keymap = Keymap {
        bindings: [("note::SaveNote".to_owned(), vec!["ctrl-shift-s".to_owned()])]
            .into_iter()
            .collect(),
    };
    let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("old save key");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("unsaved note"),
        "# Alpha\n\n- one\n- two"
    );

    cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-s", cx))
        .expect("custom save key");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("saved note"),
        "# Alpha\n\n- one\n- two!"
    );
}

#[gpui_kit::test]
fn unknown_actions_and_keys_leave_defaults_working(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let keymap = Keymap {
        bindings: [
            ("future::Action".to_owned(), vec!["ctrl-o".to_owned()]),
            (
                "palette::OpenNotes".to_owned(),
                vec!["ctrl-banana".to_owned()],
            ),
        ]
        .into_iter()
        .collect(),
    };
    let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-o", cx);
        assert!(window.try_find("palette").is_none());
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_some());
    })
    .expect("invalid entries fall back to defaults");
}

#[gpui_kit::test]
fn empty_binding_array_disables_an_action(cx: &mut TestAppContext) {
    let keymap = Keymap {
        bindings: [("palette::OpenNotes".to_owned(), Vec::new())]
            .into_iter()
            .collect(),
    };
    let (handle, _) = open_shell_with_keymap(None, &keymap, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_none());
    })
    .expect("empty override disables the action");
}

#[gpui_kit::test]
fn escape_closes_the_palette_before_clearing_the_query(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        window.input("hme", cx);
        assert!(window.try_find("palette").is_some());

        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());

        // Focus returns to the shell, so sidebar keys work again.
        window.press("down", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));
    })
    .expect("escape closes palette");
}

#[gpui_kit::test]
fn palette_cancel_returns_focus_to_the_editor_that_opened_it(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "the editor starts focused"
        );
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_some());
        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "closing the switcher must return focus to the editor"
        );
        window.input("x", cx);
    })
    .expect("focus returns to the editor");
    cx.run_until_parked();

    assert!(
        cx.update(|cx| editor_value(shell.read(cx), cx))
            .contains('x'),
        "typing after cancel must reach the buffer"
    );
}

#[gpui_kit::test]
fn command_palette_reloads_notes(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        assert_eq!(
            command_rows(window),
            [
                "Go to note",
                "Search notes",
                "New note",
                "New folder",
                "New project",
                "Use folder as project",
                "Capture task",
                "Open inbox",
                "New calendar event",
                // The palette shows the rows that fit; grouping commands follow.
                "Go to calendar",
                "Go to tasks"
            ]
        );
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("reload", window, cx));
            }
        });
        window.render_frame(cx);
    })
    .expect("command palette");

    write(&temp.path().join("added.md"), "added");

    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("run reload");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("palette").is_none());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("4 notes"), "status was {status:?}");
    })
    .expect("reloaded notes");
}

#[gpui_kit::test]
fn command_palette_switches_mode_and_quits(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("capture", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open capture");
    cx.run_until_parked();

    let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
    assert_eq!(mode, Some(PaletteMode::Capture));

    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("go to note", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("switch to note mode");
    cx.run_until_parked();

    let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
    assert_eq!(mode, Some(PaletteMode::Notes));

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("quit", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("run quit");
    cx.run_until_parked();

    cx.update(|cx| assert!(shell.read(cx).palette.is_none()));
}

#[gpui_kit::test]
fn new_note_creates_opens_and_refuses_dot_names(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-n", cx);
        window.input("project plan", cx);
        window.press("enter", cx);
    })
    .expect("create note");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("project plan.md")).expect("created note"),
        ""
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("palette").is_none());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("4 notes"), "status was {status:?}");
        assert!(active_path(shell.read(cx)).is_some());
        assert_eq!(shell.read(cx).tabs.len(), 2);
    })
    .expect("new note open");

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-shift-n", cx);
        window.input(".hidden", cx);
        window.press("enter", cx);
    })
    .expect("refuse hidden name");
    assert!(!temp.path().join(".hidden.md").exists());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let row = window.find("new-note-message");
        let message = row.label().expect("message");
        assert!(message.contains("dot-prefixed"), "message was {message:?}");
    })
    .expect("refusal shown");
}

#[gpui_kit::test]
fn zoom_keys_scale_the_rem_and_clamp(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

    fn press(handle: AnyWindowHandle, key: &str, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| window.press(key, cx))
            .expect("zoom key");
        cx.run_until_parked();
    }
    fn rem(handle: AnyWindowHandle, cx: &mut TestAppContext) -> f32 {
        cx.update_window(handle, |_, window, _| f32::from(window.rem_size()))
            .expect("rem size")
    }

    assert_eq!(rem(handle, cx), 16.0);

    press(handle, "ctrl-=", cx);
    assert!((rem(handle, cx) - 17.6).abs() < 0.01);
    let label = cx
        .update_window(handle, |_, window, _| {
            window.find("status-zoom").label().map(str::to_owned)
        })
        .expect("zoom label");
    assert!(
        label.as_ref().is_some_and(|label| label.contains("110%")),
        "{label:?}"
    );

    press(handle, "ctrl--", cx);
    assert_eq!(rem(handle, cx), 16.0);

    for _ in 0..20 {
        press(handle, "ctrl--", cx);
    }
    assert!((rem(handle, cx) - 8.0).abs() < 0.01);
    assert_eq!(cx.update(|cx| shell.read(cx).zoom), 0.5);

    for _ in 0..30 {
        press(handle, "ctrl-=", cx);
    }
    assert!((rem(handle, cx) - 32.0).abs() < 0.01);
    assert_eq!(cx.update(|cx| shell.read(cx).zoom), 2.0);

    press(handle, "ctrl-0", cx);
    assert!((rem(handle, cx) - 16.0).abs() < 0.01);
}

#[gpui_kit::test]
fn top_bar_file_menu_creates_a_note(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("top-bar").is_some());
        window.click("menu-file", cx);
        window.render_frame(cx);
        assert_eq!(
            menu_rows(window),
            [
                "New note",
                "New folder",
                "New project",
                "Save",
                "Rename note",
                "Move note to trash",
                "Go to note",
                "Search notes",
                "Reload notes",
                "Quit"
            ]
        );
        window.click("menu-file-new-note", cx);
    })
    .expect("open new note from File menu");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("palette").is_some());
        window.input("from toolbar", cx);
        window.press("enter", cx);
    })
    .expect("create note");
    cx.run_until_parked();

    assert!(temp.path().join("from toolbar.md").is_file());
}

#[gpui_kit::test]
fn top_bar_view_menu_exposes_panes(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(
            menu_rows(window),
            [
                "Notes",
                "Tasks",
                "Calendar",
                "Projects",
                "Toggle preview",
                "Readable line width",
                "Sidebar",
                "Status bar",
                "Sidebar on the right",
                "Dark theme",
                "Zoom in",
                "Zoom out",
                "Reset zoom"
            ]
        );
        window.click("menu-view-zoom-in", cx);
        window.render_frame(cx);
        let label = window
            .find("status-zoom")
            .label()
            .expect("zoom label")
            .to_owned();
        assert!(label.contains("110%"), "{label:?}");
        assert!(menu_rows(window).is_empty());
    })
    .expect("view menu");
}

#[gpui_kit::test]
fn view_menu_toggles_the_theme_and_saves_it(cx: &mut TestAppContext) {
    let config = tempfile::tempdir().expect("config dir");
    let data = tempfile::tempdir().expect("data dir");
    let state = tempfile::tempdir().expect("state dir");
    let paths = app_runtime::AppPaths::from_dirs(
        config.path().to_path_buf(),
        data.path().to_path_buf(),
        state.path().to_path_buf(),
    );
    let (handle, shell) = open_shell_with_paths(
        None,
        ShellPaths {
            app: Some(paths),
            ..Default::default()
        },
        cx,
    );
    cx.update(|cx| crate::theme::init(cx, app_runtime::Theme::Dark));
    shell.update(cx, |shell, _| shell.zoom = 1.5);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        window.click("menu-view-theme", cx);
    })
    .expect("toggle theme");

    let saved = fs::read_to_string(config.path().join("settings.json")).expect("saved settings");
    assert!(saved.contains(r#""theme": "light""#), "settings: {saved}");
    cx.update(|cx| {
        let theme = Theme::global(cx);
        assert_eq!(theme.mode, ThemeMode::Light);
        // The mode change reloads the registered theme; the zoom must survive it.
        assert_eq!(theme.font_size, px(BASE_FONT_SIZE * 1.5));
        assert_eq!(theme.mono_font_size, px(BASE_MONO_SIZE * 1.5));
    });
}

#[gpui_kit::test]
fn view_menu_hides_panels_and_moves_the_sidebar(cx: &mut TestAppContext) {
    // A vault keeps the sidebar real: without one the no-vault state owns the
    // window whatever the stored layout says.
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.click("menu-view-sidebar", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).layout.sidebar);
        // The panel stays mounted for its collapse; the rail keeps the way back.
        assert!(window.try_find("sidebar-rail").is_some());

        window.click("menu-view", cx);
        window.click("menu-view-status", cx);
        window.render_frame(cx);
        assert!(window.try_find("status").is_none());
        assert!(!shell.read(cx).layout.status_bar);
    })
    .expect("hide panels");

    cx.executor().advance_clock(motion::ENTER * 4);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("sidebar").is_none());

        window.click("menu-view", cx);
        window.click("menu-view-sidebar", cx);
        window.click("menu-view", cx);
        window.click("menu-view-sidebar-right", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).layout.sidebar_side, SidebarSide::Right);
        assert!(window.try_find("sidebar").is_some());
    })
    .expect("restore and move the sidebar");
}

#[gpui_kit::test]
fn view_menu_readable_width_centers_notes_and_persists(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let state = tempfile::tempdir().expect("state dir");
    let layout_path = state.path().join("layout");
    let (handle, shell) = open_shell_with_paths(
        Some(temp.path().to_path_buf()),
        ShellPaths {
            zoom: Some(state.path().join("zoom")),
            ..Default::default()
        },
        cx,
    );
    reveal_menu_bar(handle, cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(size(px(1400.), px(900.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("alpha.md".into(), OpenMode::Replace, window, cx)
        });
    })
    .expect("open alpha");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).layout.readable_width);
        let pane = window.find("note-editor").bounds();
        let column = window.find("note-editor-column").bounds();
        assert_eq!(
            column.size.width,
            px(42. * f32::from(window.rem_size())),
            "{column:?}"
        );
        assert!(
            column.left() > pane.left() && column.right() < pane.right(),
            "centered: {column:?} in {pane:?}"
        );

        window.click("menu-view", cx);
        window.render_frame(cx);
        window.click("menu-view-readable-width", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).layout.readable_width);
        let pane = window.find("note-editor").bounds();
        let column = window.find("note-editor-column").bounds();
        assert_eq!(column.size.width, pane.size.width, "{column:?} in {pane:?}");

        // Reading shares the same measure.
        window.press("f5", cx);
        window.render_frame(cx);
        let pane = window.find("note-preview").bounds();
        let column = window.find("note-preview-column").bounds();
        assert_eq!(column.size.width, pane.size.width, "{column:?} in {pane:?}");
    })
    .expect("readable width");

    let saved = fs::read_to_string(&layout_path).expect("saved layout");
    assert!(saved.contains("readable_width=0"), "{saved}");
    assert!(!Layout::load(&layout_path).readable_width);
}

#[gpui_kit::test]
fn top_bar_settings_menu_lists_config_files(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-settings", cx);
        window.render_frame(cx);
        assert_eq!(
            menu_rows(window),
            [
                "Change vault folder…",
                "Open config folder",
                "Open settings.json",
                "Open keymap.json"
            ]
        );
    })
    .expect("settings menu");
}

#[gpui_kit::test]
fn choosing_a_vault_opens_it_and_remembers_it(cx: &mut TestAppContext) {
    let first = fixture_vault();
    let second = tempfile::tempdir().expect("second vault");
    write(&second.path().join("gamma.md"), "Gamma body");
    let config = tempfile::tempdir().expect("config dir");
    let data = tempfile::tempdir().expect("data dir");
    let state = tempfile::tempdir().expect("state dir");
    let paths = app_runtime::AppPaths::from_dirs(
        config.path().to_path_buf(),
        data.path().to_path_buf(),
        state.path().to_path_buf(),
    );
    let (handle, shell) = open_shell_with_paths(
        Some(first.path().to_path_buf()),
        ShellPaths {
            app: Some(paths),
            ..Default::default()
        },
        cx,
    );
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-settings", cx);
        window.render_frame(cx);
        window.click("menu-settings-vault", cx);
    })
    .expect("choose vault");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response({
        let chosen = second.path().to_path_buf();
        move |options| {
            assert!(options.directories);
            assert!(!options.files);
            assert!(!options.multiple);
            Some(vec![chosen])
        }
    });
    cx.run_until_parked();

    let (name, index_path, tabs) = cx.update(|cx| {
        let shell = shell.read(cx);
        (
            shell.vault.as_ref().map(|vault| vault.name.clone()),
            shell.index_path.clone(),
            tab_paths(shell),
        )
    });
    assert_eq!(
        name.as_deref(),
        second.path().file_name().and_then(|name| name.to_str())
    );
    assert!(tabs.is_empty(), "tabs from the old vault: {tabs:?}");
    assert!(
        index_path.expect("index path").starts_with(data.path()),
        "index should move to the new vault"
    );

    let saved = fs::read_to_string(config.path().join("settings.json")).expect("saved settings");
    let canonical = fs::canonicalize(second.path()).expect("canonical vault");
    assert!(
        saved.contains(canonical.to_str().expect("utf8 vault path")),
        "settings: {saved}"
    );
}

#[gpui_kit::test]
fn changing_vault_with_a_dirty_tab_is_refused(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " changed", cx);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-settings", cx);
        window.render_frame(cx);
        window.click("menu-settings-vault", cx);
    })
    .expect("refuse vault change");
    assert!(!cx.did_prompt_for_paths(), "the picker must stay closed");

    let notice = cx
        .update(|cx| shell.read(cx).notes_notice.clone())
        .expect("vault refusal notice");
    assert_eq!(notice.message, UNSAVED_VAULT);
    assert_eq!(notice.tone, NoticeTone::Danger);
}

#[gpui_kit::test]
fn search_finds_body_hits_and_rebuilds_a_missing_index(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    assert!(!index.exists());
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index.clone(), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
        assert!(window.try_find("palette").is_some());
    })
    .expect("open search");
    settle_search(cx);
    assert!(index.exists(), "opening search rebuilt the missing index");

    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("type query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Alpha"]);
        let status = window.find("search-status");
        assert_eq!(status.label(), Some("1 match"));
        let row = window.find("search-hit-0");
        let row = row.label().expect("search row");
        assert!(row.contains("alpha.md"), "row: {row:?}");
        assert!(row.contains("[needle]"), "row: {row:?}");

        // Escape closes the overlay and returns focus to the shell.
        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());
        window.press("up", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));

        // A title-only match is found too.
        window.press("ctrl-shift-f", cx);
    })
    .expect("search results");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("Beta", cx))
        .expect("title query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Beta"]);
        assert_eq!(window.find("search-status").label(), Some("1 match"));
    })
    .expect("title match");
}

#[gpui_kit::test]
fn search_enter_opens_the_note_at_the_first_match(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let alpha = temp.path().join("alpha.md");
    let before = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("open hit");
    cx.run_until_parked();

    let (path, text, selected) = cx.update(|cx| {
        let shell = shell.read(cx);
        let (path, content) = loaded_note(shell);
        let editor = active_editor(shell);
        (path, content.text, editor.read(cx).cursor())
    });
    assert_eq!(path, "alpha.md");
    let expected = text.find("needle").expect("needle offset");
    assert_eq!(selected, expected);
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), before);

    // A hit in another note arrives after its background read.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search again");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("another", cx))
        .expect("type second query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("open second hit");
    cx.run_until_parked();

    let (path, text, selected) = cx.update(|cx| {
        let shell = shell.read(cx);
        let (path, content) = loaded_note(shell);
        let editor = active_editor(shell);
        (path, content.text, editor.read(cx).cursor())
    });
    assert_eq!(path, "folder/beta.md");
    let expected = text.find("another").expect("another offset");
    assert_eq!(selected, expected);
}

#[gpui_kit::test]
fn search_empty_query_clears_and_no_matches_is_reported(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("search-empty").label(),
            Some("Type to search notes")
        );
        window.input("needle", cx);
    })
    .expect("type query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Alpha"]);
        for _ in 0.."needle".len() {
            window.press("backspace", cx);
        }
    })
    .expect("clear query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(command_rows(window).is_empty());
        assert!(window.try_find("search-status").is_none());
        assert_eq!(
            window.find("search-empty").label(),
            Some("Type to search notes")
        );
        window.input("zzzz", cx);
    })
    .expect("no-match query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(command_rows(window).is_empty());
        assert!(window.try_find("search-status").is_none());
        assert_eq!(
            window.find("search-empty").label(),
            Some("No results found.")
        );
    })
    .expect("no matches");
}

#[gpui_kit::test]
fn reload_notes_refreshes_the_search_index(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    // Build the index once, then leave search.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("escape", cx))
        .expect("close search");

    // A note added after the index was built is invisible until reload.
    write(&temp.path().join("fresh.md"), "# Fresh\n\nkumquat\n");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("reload", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("reload notes");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-f", cx))
        .expect("reopen search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("kumquat", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Fresh"]);
    })
    .expect("refreshed index");
}

#[gpui_kit::test]
fn stale_search_result_cannot_replace_a_newer_query(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
        shell.update(cx, |shell, cx| {
            let hit = |path: &str, title: &str| SearchHit {
                path: path.to_owned(),
                title: title.to_owned(),
                snippet: title.to_owned(),
            };
            shell.search_load_id = 2;
            shell.apply_search(1, Ok(vec![hit("alpha.md", "stale")]), cx);
            let palette = shell.palette.as_ref().expect("search palette");
            assert!(palette.hits.is_empty(), "stale result must be dropped");

            shell.apply_search(2, Ok(vec![hit("folder/beta.md", "fresh")]), cx);
            let palette = shell.palette.as_ref().expect("search palette");
            assert_eq!(palette.hits.len(), 1);
            assert_eq!(palette.hits[0].title, "fresh");
        });
    })
    .expect("stale search guard");
}

#[gpui_kit::test]
fn search_enter_prompts_before_replacing_a_dirty_buffer(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    append_to_editor(handle, "dirty", cx);
    let on_disk = fs::read_to_string(&alpha).expect("alpha");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("another", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Beta"]);
        window.press("enter", cx);
    })
    .expect("open hit");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
    })
    .expect("replace prompt");
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(loaded_note(shell).0, "alpha.md");
        assert!(shell.pending_replace.is_some());
        assert!(shell.palette.is_none());
    });
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("replace-discard", cx);
    })
    .expect("discard and open the hit");
    cx.run_until_parked();

    let (path, text, selected) = cx.update(|cx| {
        let shell = shell.read(cx);
        let (path, content) = loaded_note(shell);
        let editor = active_editor(shell);
        (path, content.text, editor.read(cx).cursor())
    });
    assert_eq!(path, "folder/beta.md");
    let expected = text.find("another").expect("another offset");
    assert_eq!(selected, expected);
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

#[gpui_kit::test]
fn ctrl_enter_opens_a_wikilink_with_alias_and_heading(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    let text = cx.update(|cx| editor_value(shell.read(cx), cx));
    let alias = text.find("folder/beta|").expect("alias link") + 2;
    let heading = text.find("#Beta").expect("heading link") + 1;

    set_caret(&shell, alias, cx);
    press_ctrl_enter(handle, cx);
    assert_eq!(
        cx.update(|cx| loaded_note(shell.read(cx)).0),
        "folder/beta.md"
    );

    // Back to alpha: the heading suffix resolves to the same note.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("reopen alpha");
    cx.run_until_parked();
    set_caret(&shell, heading, cx);
    press_ctrl_enter(handle, cx);
    assert_eq!(
        cx.update(|cx| loaded_note(shell.read(cx)).0),
        "folder/beta.md"
    );
}

#[gpui_kit::test]
fn ctrl_enter_creates_a_missing_wikilink_once(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("alpha.md"),
        "# Alpha\n\nDraft [[Fresh Note]].\n",
    );
    let created = temp.path().join("Fresh Note.md");
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    let offset = cx.update(|cx| {
        editor_value(shell.read(cx), cx)
            .find("Fresh Note")
            .expect("link")
            + 2
    });

    set_caret(&shell, offset, cx);
    press_ctrl_enter(handle, cx);
    assert_eq!(
        cx.update(|cx| loaded_note(shell.read(cx)).0),
        "Fresh Note.md"
    );
    assert_eq!(fs::read(&created).expect("created note"), b"");

    // The target now resolves, so a second open reads it instead of writing.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("reopen alpha");
    cx.run_until_parked();
    set_caret(&shell, offset, cx);
    press_ctrl_enter(handle, cx);
    assert_eq!(
        cx.update(|cx| loaded_note(shell.read(cx)).0),
        "Fresh Note.md"
    );
    assert_eq!(fs::read(&created).expect("created note"), b"");
    let copies = fs::read_dir(temp.path())
        .expect("vault")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name() == "Fresh Note.md")
        .count();
    assert_eq!(copies, 1);
}

#[gpui_kit::test]
fn ctrl_enter_outside_a_link_shows_a_notice(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    set_caret(&shell, 0, cx);
    press_ctrl_enter(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("note-message").label(),
            Some("No link under the cursor.")
        );
    })
    .expect("render notice");
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");
}

#[gpui_kit::test]
fn a_live_wikilink_click_opens_the_resolved_note(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("first frame");

    emit_editor_event(&shell, EditorEvent::OpenWikiLink("folder/beta".into()), cx);
    assert_eq!(
        cx.update(|cx| loaded_note(shell.read(cx)).0),
        "folder/beta.md"
    );
}

#[gpui_kit::test]
fn ctrl_enter_follows_a_wikilink_in_source_mode(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.press("ctrl-shift-m", cx);
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(SOURCE_MODE));
    })
    .expect("source mode");
    let offset = cx.update(|cx| {
        editor_value(shell.read(cx), cx)
            .find("folder/beta|")
            .expect("link")
            + 2
    });
    set_caret(&shell, offset, cx);
    press_ctrl_enter(handle, cx);
    assert_eq!(
        cx.update(|cx| loaded_note(shell.read(cx)).0),
        "folder/beta.md"
    );
}

#[gpui_kit::test]
fn a_live_markdown_link_opens_a_local_note_and_refuses_other_schemes(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("first frame");

    emit_editor_event(&shell, EditorEvent::OpenLink("folder/beta.md".into()), cx);
    assert_eq!(
        cx.update(|cx| loaded_note(shell.read(cx)).0),
        "folder/beta.md"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("reopen alpha");
    cx.run_until_parked();
    emit_editor_event(
        &shell,
        EditorEvent::OpenLink("mailto:team@example.com".into()),
        cx,
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("note-message").label(),
            Some("Cannot open mailto:team@example.com.")
        );
    })
    .expect("unsupported link notice");
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");
}

#[gpui_kit::test]
fn a_link_replace_starts_the_new_note_at_the_top(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("long.md"), &"line\n".repeat(4_000));
    write(&temp.path().join("short.md"), "short\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let end = cx.update(|cx| editor_value(shell.read(cx), cx).len());
    set_caret(&shell, end, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
    })
    .expect("scroll to the end");
    assert!(
        cx.update(|cx| shell.read(cx).tabs[0].scroll.offset().y < px(0.)),
        "the long note did not scroll"
    );

    emit_editor_event(&shell, EditorEvent::OpenLink("short.md".into()), cx);
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "short.md");
    assert_eq!(
        cx.update(|cx| shell.read(cx).tabs[0].scroll.offset().y),
        px(0.),
        "a replaced note must start at the top"
    );
}

#[gpui_kit::test]
fn ctrl_enter_prompts_before_replacing_a_dirty_buffer(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let alpha = temp.path().join("alpha.md");
    let on_disk = fs::read_to_string(&alpha).expect("alpha");
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    let offset = cx.update(|cx| {
        editor_value(shell.read(cx), cx)
            .find("folder/beta|")
            .expect("link")
            + 2
    });
    append_to_editor(handle, " dirty", cx);

    set_caret(&shell, offset, cx);
    press_ctrl_enter(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
    })
    .expect("replace prompt");
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(loaded_note(shell).0, "alpha.md");
        assert!(shell.pending_replace.is_some());
    });
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);
}

#[gpui_kit::test]
fn links_pane_lists_backlinks_and_opens_one(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("open beta");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-links", cx);
    })
    .expect("open links pane");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-links").selected(), Some(true));
        assert_eq!(window.find("backlink-0").label(), Some("alpha.md"));
        window.press("enter", cx);
    })
    .expect("open backlink by keyboard");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");

    // Click-through works too.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .expect("reopen beta");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-links", cx);
    })
    .expect("reopen links pane");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("backlink-0", cx);
    })
    .expect("open backlink by click");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");
}

#[gpui_kit::test]
fn links_pane_shows_no_backlinks(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-links", cx);
    })
    .expect("open links pane");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("sidebar-empty").label(), Some("No backlinks"));
    })
    .expect("empty backlinks");
}

#[gpui_kit::test]
fn links_pane_reports_a_missing_index_and_keeps_editing_usable(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-links", cx);
        window.render_frame(cx);
        let error = window.find("links-error");
        let error = error.label().expect("links error");
        assert!(error.contains("unavailable"), "error was {error:?}");
        window.click("tab-notes", cx);
    })
    .expect("index error");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-editor").is_some());
        window.press("ctrl-end", cx);
        window.input(" still editable", cx);
    })
    .expect("editing after index error");
    assert!(cx.update(|cx| editor_value(shell.read(cx), cx).ends_with(" still editable")));
}

#[gpui_kit::test]
fn links_pane_refreshes_after_save(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    let index = temp.path().join("index.sqlite3");
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    append_to_editor(handle, "\n[[alpha]]", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-links", cx);
    })
    .expect("open links pane");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("sidebar-empty").label(), Some("No backlinks"));
        window.press("ctrl-s", cx);
    })
    .expect("save while links are visible");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("backlink-0").label(), Some("alpha.md"));
    })
    .expect("refreshed backlinks");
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

#[gpui_kit::test]
fn editing_then_ctrl_s_writes_the_exact_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean start");

    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(tab_dirty(window, shell.read(cx), cx));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("unsaved"), "status was {status:?}");
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        window.press("ctrl-s", cx);
    })
    .expect("save note");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(!status.contains("unsaved"), "status was {status:?}");
    })
    .expect("clean after save");
    let (_, content) = cx.update(|cx| loaded_note(shell.read(cx)));
    assert_eq!(
        content,
        Vault::open(temp.path())
            .expect("open fixture")
            .read_note("alpha.md")
            .expect("read saved note")
    );
}

#[gpui_kit::test]
fn external_change_refuses_save_and_reload_takes_the_disk_version(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    write(&temp.path().join("alpha.md"), "changed elsewhere\n");

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("refused save");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("disk note"),
        "changed elsewhere\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_some());
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(
            editor_value(shell.read(cx), cx),
            "# Alpha\n\n- one\n- two!",
            "the user buffer must survive the refusal"
        );
    })
    .expect("conflict shown");

    cx.update_window(handle, |_, window, cx| window.click("note-reload", cx))
        .expect("reload");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "changed elsewhere\n");
    })
    .expect("disk version loaded");
}

#[gpui_kit::test]
fn explicit_overwrite_replaces_the_newer_disk_version(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    write(&temp.path().join("alpha.md"), "changed elsewhere\n");

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("refused save");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.click("note-overwrite", cx))
        .expect("overwrite");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read written note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("conflict resolved");
}

#[gpui_kit::test]
fn switching_with_unsaved_text_prompts_and_saves(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("open target");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("replace-prompt").is_some());
        assert_eq!(
            window.find("replace-prompt").label(),
            Some("Save changes to alpha.md before opening folder/beta.md?")
        );
        assert_eq!(shell.read(cx).tabs.len(), 1);
        window.click("replace-save", cx);
    })
    .expect("prompt then save");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("saved alpha"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert!(window.try_find("replace-prompt").is_none());
        assert_eq!(window.find("note-1").selected(), Some(true));
        assert_eq!(shell.read(cx).tabs.len(), 1);
    })
    .expect("replaced after save");
}

#[gpui_kit::test]
fn failed_save_keeps_the_buffer_and_dirty_state(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;

    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    append_to_editor(handle, "!", cx);
    let dir = temp.path().to_path_buf();
    let permissions = fs::metadata(&dir).expect("vault metadata").permissions();
    let mut readonly = permissions.clone();
    readonly.set_mode(0o555);
    fs::set_permissions(&dir, readonly).expect("make vault read-only");

    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("failed save");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window.find("note-message");
        let message = message.label().expect("save error");
        assert!(message.contains("write note"), "message was {message:?}");
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("save error shown");

    fs::set_permissions(&dir, permissions).expect("restore vault permissions");
    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("retry save");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert!(window.try_find("note-message").is_none());
    })
    .expect("clean after retry");
}

#[gpui_kit::test]
fn f5_switches_modes_without_losing_the_buffer_or_dirty_state(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-editor").is_some());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));

        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        assert!(window.try_find("note-editor").is_none());
        assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");

        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-editor").is_some());
        assert!(window.try_find("note-preview").is_none());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("toggle modes");
}

#[gpui_kit::test]
fn quick_switcher_enter_opens_a_clean_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        window.input("beta", cx);
    })
    .expect("type the switcher query");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open beta from the switcher");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert_eq!(editor_value(shell.read(cx), cx), "Beta body\n");
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean opened buffer");
}

#[gpui_kit::test]
fn source_mode_toggles_the_same_buffer_and_f5_returns_to_it(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    set_caret(&shell, 21, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));

        window.press("ctrl-shift-m", cx);
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(SOURCE_MODE));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
        assert!(tab_dirty(window, shell.read(cx), cx));

        // Source is the same buffer: typing continues at the same caret.
        window.input("?", cx);
        assert_eq!(
            editor_value(shell.read(cx), cx),
            "# Alpha\n\n- one\n- two!?"
        );
        assert_eq!(active_editor(shell.read(cx)).read(cx).cursor(), 22);

        // Reading returns to the previous editing mode, not to Live.
        window.press("f5", cx);
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
        window.press("f5", cx);
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(SOURCE_MODE));

        // Undo survives the mode switches.
        window.press("ctrl-z", cx);
        window.render_frame(cx);
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("source mode");
}

#[gpui_kit::test]
fn live_and_source_modes_are_per_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-m", cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("folder/beta.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open a second tab");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));

        shell.update(cx, |shell, cx| shell.activate_tab(0, window, cx));
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(SOURCE_MODE));

        shell.update(cx, |shell, cx| shell.activate_tab(1, window, cx));
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
    })
    .expect("per-tab modes");
}

#[gpui_kit::test]
fn a_live_task_checkbox_dirties_the_buffer_and_saves_on_request(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("tasks.md"), "- [ ] first task\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        // The painted checkbox sits at the left of the first line inside the
        // readable column.
        window.click_at("note-editor-column", point(px(38.), px(16.)), cx);
        window.render_frame(cx);
        assert_eq!(editor_value(shell.read(cx), cx), "- [x] first task\n");
        assert!(tab_dirty(window, shell.read(cx), cx));
    })
    .expect("toggle the checkbox");

    assert_eq!(
        fs::read_to_string(temp.path().join("tasks.md")).expect("task file"),
        "- [ ] first task\n",
        "a checkbox click must not write the file"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-s", cx);
    })
    .expect("save the checked task");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("tasks.md")).expect("task file"),
        "- [x] first task\n"
    );
}

#[gpui_kit::test]
fn preview_refuses_a_note_over_the_line_limit(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("long.md"),
        &"- item\n".repeat(PREVIEW_MAX_LINES + 1),
    );
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        window.render_frame(cx);

        assert!(window.try_find("note-preview").is_none());
        assert!(window.try_find("note-editor").is_some());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        let message = window.find("note-message");
        let message = message.label().expect("message");
        assert!(
            message.contains("Preview is limited"),
            "unexpected message: {message:?}"
        );
    })
    .expect("refused preview");
}

#[gpui_kit::test]
fn a_preview_that_reloads_over_the_line_limit_returns_to_raw(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());

        let text = "- item\n".repeat(PREVIEW_MAX_LINES + 1);
        fs::write(temp.path().join("alpha.md"), &text).expect("write long note");
        let content = Vault::open(temp.path())
            .expect("reopen vault")
            .read_note("alpha.md")
            .expect("read long note");
        shell.update(cx, |shell, cx| {
            let tab = shell.tabs.get_mut(0).expect("first tab");
            assert!(tab.preview);
            tab.set_loaded(Ok(content), window, cx);
        });

        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_none());
        assert!(window.try_find("note-editor").is_some());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        let message = window.find("note-message");
        assert!(
            message
                .label()
                .is_some_and(|message| message.contains("Preview is limited")),
            "preview was not refused after reload"
        );
    })
    .expect("reload over the limit");
}

#[gpui_kit::test]
fn preview_follows_unsaved_buffer_edits(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| window.press("f5", cx))
        .expect("enter preview");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("two!")),
            "preview did not show the dirty buffer: {texts:?}"
        );

        window.press("f5", cx);
        window.input("?", cx);
        window.press("f5", cx);
    })
    .expect("edit then preview");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("two!?")),
            "preview did not follow the next edit: {texts:?}"
        );
    })
    .expect("preview follows the buffer");
}

#[gpui_kit::test]
fn preview_hides_the_yaml_frontmatter_envelope(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("note.md"),
        "---\ntitle: Hidden\n---\n\n# Body\n\nVisible text\n",
    );
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.press("f5", cx);
        window.render_frame(cx);
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("Visible text")),
            "preview lost the body: {texts:?}"
        );
        assert!(
            !texts.iter().any(|text| text.contains("title: Hidden")),
            "preview rendered the frontmatter: {texts:?}"
        );
    })
    .expect("preview without frontmatter");
}

#[gpui_kit::test]
fn saving_from_preview_writes_the_buffer_and_still_refuses_external_changes(
    cx: &mut TestAppContext,
) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        window.press("ctrl-s", cx);
    })
    .expect("save from preview");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean preview after save");

    write(&temp.path().join("alpha.md"), "changed elsewhere\n");
    cx.update_window(handle, |_, window, cx| {
        window.press("f5", cx);
        window.input("?", cx);
        window.press("f5", cx);
        window.render_frame(cx);
        window.press("ctrl-s", cx);
    })
    .expect("refused save from preview");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("disk note"),
        "changed elsewhere\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        assert!(window.try_find("note-conflict").is_some());
        assert!(tab_dirty(window, shell.read(cx), cx));
        window.click("note-reload", cx);
    })
    .expect("reload from preview");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "changed elsewhere\n");
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("changed elsewhere")),
            "preview did not take the disk version: {texts:?}"
        );
    })
    .expect("reloaded preview");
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

fn open_task_pane(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-t", cx);
    })
    .expect("open tasks");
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

fn open_due_pane(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-g", cx);
    })
    .expect("open by due");
    cx.run_until_parked();
}

fn open_project_pane(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-b", cx);
    })
    .expect("open projects");
    cx.run_until_parked();
}

/// One folder project with a repo and tasks, plus one bad marker.
fn project_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    init_repo(&temp.path().join("repo"));
    write(
        &temp.path().join("Projects/Sic/_project.md"),
        "---\nrepo: repo\n---\n# Sic\n",
    );
    write(
        &temp.path().join("Projects/Sic/alpha.md"),
        "- [ ] model task 📅 2026-12-01\n- [x] old task\n- [-] cancelled task\n",
    );
    write(
        &temp.path().join("Projects/Sic/notes/parser.md"),
        "# Parser\n",
    );
    write(
        &temp.path().join("Projects/Broken/_project.md"),
        "---\nrepo: [broken\n---\n",
    );
    write(&temp.path().join("plain.md"), "# Plain\n");
    temp
}

/// Two projects and four events: two linked to Sic, one to Zeta, one past.
fn project_event_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Projects/Sic/_project.md"), "# Sic\n");
    write(&temp.path().join("Projects/Sic/alpha.md"), "# Alpha\n");
    write(&temp.path().join("Projects/Zeta/_project.md"), "# Zeta\n");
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

/// A `type: project` note outside any marker folder: an ordinary note now.
fn typed_project_note_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("Projects/Zed.md"),
        "---\ntype: project\ntitle: Zed\nrepos: [repo]\n---\n- [ ] legacy task\n",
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

#[gpui_kit::test]
fn calendar_month_shows_events_and_navigates(cx: &mut TestAppContext) {
    let (temp, today, tomorrow) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    let month = calendar_view::month_label(today);
    let week = calendar_view::week_label(&calendar_view::week_days(tomorrow));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert!(window.try_find("calendar").is_some());
        assert!(window.try_find("calendar-month-grid").is_some());
        assert!(window.try_find("calendar-sidebar").is_some());
        let status = window
            .find("status-vault")
            .label()
            .expect("status")
            .to_owned();
        assert!(status.starts_with("4 events"), "{status:?}");
        assert_eq!(window.find("calendar-title").label(), Some(month.as_str()));
        assert_eq!(
            window.find(format!("calendar-day-{today}")).label(),
            Some(today.to_string().as_str())
        );
        assert_eq!(
            window.find(format!("calendar-day-{today}")).selected(),
            Some(true)
        );
        // The grid cell and the selected-day list both carry the event.
        assert_eq!(window.find_all_by_label("Release day").len(), 2);
        // The sidebar keeps the events the month cell has no room for.
        assert!(window.try_find_by_label("09:00 Standup").is_some());
        assert_eq!(window.find_all_by_label("12:00 ↻ Weekly").len(), 1);
        assert!(window.try_find_by_label("Hidden").is_none());

        // Selected day follows the arrow keys; pagedown moves a month and t returns.
        window.press("left", cx);
        assert_eq!(
            window
                .find(format!(
                    "calendar-day-{}",
                    today.yesterday().expect("yesterday")
                ))
                .selected(),
            Some(true)
        );
        window.press("right", cx);
        window.press("pagedown", cx);
        let next_month = today
            .checked_add(jiff::Span::new().months(1))
            .expect("next month");
        assert_eq!(
            window.find("calendar-title").label(),
            Some(calendar_view::month_label(next_month).as_str())
        );
        window.press("t", cx);

        // The extra events on today are behind a link that opens the week.
        let more = format!("calendar-more-{today}");
        assert_eq!(window.find(more.clone()).label(), Some("+2 more"));
        window.click(more, cx);
        assert!(window.try_find("calendar-week-grid").is_some());
        assert_eq!(
            window.find(format!("calendar-day-{today}")).selected(),
            Some(true)
        );
        assert_eq!(window.find_all_by_label("09:00 Standup").len(), 2);
        assert_eq!(window.find_all_by_label("15:00 Focus block").len(), 2);
        window.press("m", cx);
        assert!(window.try_find("calendar-month-grid").is_some());

        // A day click selects that cell; the week view lists the same events.
        window.click(format!("calendar-day-{tomorrow}"), cx);
        assert_eq!(
            window.find(format!("calendar-day-{tomorrow}")).selected(),
            Some(true)
        );
        // The cell center can land on an event pill, which opens its editor.
        if window.try_find("calendar-editor").is_some() {
            window.click("calendar-editor-cancel", cx);
        }
        window.press("w", cx);
        assert!(window.try_find("calendar-week-grid").is_some());
        assert_eq!(window.find("calendar-title").label(), Some(week.as_str()));
        assert_eq!(window.find_all_by_label("12:00 ↻ Weekly").len(), 2);

        window.press("m", cx);
        assert!(window.try_find("calendar-month-grid").is_some());
        window.press("escape", cx);
        assert!(window.try_find("calendar").is_none());
        window.press("ctrl-shift-c", cx);
        assert!(window.try_find("calendar").is_some());
        window.press("ctrl-shift-c", cx);
        assert!(window.try_find("calendar").is_none());
    })
    .expect("calendar month view");

    // Opening the calendar and closing it keeps an unsaved buffer intact.
    append_to_editor(handle, " draft", cx);
    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_some());
        let status = window
            .find("status-vault")
            .label()
            .expect("status")
            .to_owned();
        assert!(status.contains("4 events"), "{status:?}");
        assert!(status.contains("unsaved"), "{status:?}");
        window.press("ctrl-shift-c", cx);
    })
    .expect("close calendar");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_none());
        assert!(tab_dirty(window, shell.read(cx), cx));
    })
    .expect("note content restored");
    cx.update(|cx| {
        assert!(editor_value(shell.read(cx), cx).ends_with(" draft"));
    });
}

#[gpui_kit::test]
fn calendar_pane_is_reachable_from_the_toolbar(cx: &mut TestAppContext) {
    let (temp, today, tomorrow) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-calendar", cx);
    })
    .expect("open calendar pane");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        // The pane opens the grid and its selected-day companion together.
        assert!(window.try_find("calendar").is_some());
        assert!(window.try_find("calendar-sidebar").is_some());
        assert_eq!(shell.read(cx).pane, SidebarPane::Calendar);
        assert_eq!(window.find_all_by_label("Release day").len(), 2);
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(header.contains("Today"), "{header:?}");

        // Selecting an empty day retargets the list; no event pill eats the click.
        let empty = tomorrow
            .checked_add(jiff::Span::new().days(1))
            .expect("empty day");
        window.click(format!("calendar-day-{empty}"), cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-day-empty").is_some());
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(
            header.contains(&calendar_view::day_label(empty, today)),
            "{header:?}"
        );

        // The header's one New event action starts an event on the selected day.
        window.click("calendar-new", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        window.click("calendar-editor-cancel", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_none());

        // Selecting a lens keeps the calendar surface; the explicit close does not.
        window.click("tab-tasks", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).pane, SidebarPane::Tasks);
        assert!(window.try_find("calendar").is_some());
        assert!(window.try_find("tab-close:view").is_some());
        window.press("ctrl-shift-c", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_none());
        assert!(window.try_find("note-editor").is_some());
    })
    .expect("calendar pane from the toolbar");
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

#[gpui_kit::test]
fn calendar_day_list_orders_tasks_events_and_toggles(cx: &mut TestAppContext) {
    let (temp, today) = calendar_task_fixture();
    let tasks = temp.path().join("tasks.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let task = window.find("calendar-day-task-0").bounds().origin.y;
        let all_day = window.find("calendar-day-event-0").bounds().origin.y;
        let timed = window.find("calendar-day-event-1").bounds().origin.y;
        assert!(
            task < all_day && all_day < timed,
            "open tasks, all-day, then timed: {task:?} {all_day:?} {timed:?}"
        );
        assert_eq!(
            window.find("calendar-day-task-0").label(),
            Some("[ ] today task - tasks")
        );
        assert_eq!(
            window.find("calendar-day-event-0").label(),
            Some("Release day")
        );
        assert_eq!(
            window.find("calendar-day-event-1").label(),
            Some("09:00 Standup")
        );
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(header.contains("2 open tasks"), "{header:?}");
        assert!(header.contains("2 events"), "{header:?}");
        assert!(window.try_find(format!("calendar-due-{today}")).is_some());
        assert!(
            window.try_find("calendar-sidebar-new").is_none(),
            "the duplicate sidebar New event is gone"
        );
        window.click("calendar-day-task-toggle-0", cx);
    })
    .expect("day list and marker");
    cx.run_until_parked();

    assert!(
        fs::read_to_string(&tasks)
            .expect("tasks")
            .contains("- [x] today task"),
        "the marker toggled the source note"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("calendar").is_some(),
            "the marker must not open the note"
        );
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(header.contains("1 open task"), "{header:?}");
        // The refresh re-sorted the open task to the first slot.
        assert_eq!(
            window.find("calendar-day-task-0").label(),
            Some("[ ] second task - tasks")
        );
        window.click("calendar-day-task-0", cx);
    })
    .expect("row opens the source note");
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("tasks.md".to_owned())
    );
    assert!(!cx.update(|cx| shell.read(cx).is_dashboard_open()));
}

#[gpui_kit::test]
fn calendar_day_task_menu_toggles_without_leaving_the_calendar(cx: &mut TestAppContext) {
    let (temp, _) = calendar_task_fixture();
    let tasks = temp.path().join("tasks.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.right_click("calendar-day-task-0", cx);
    })
    .expect("day task menu");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The same task offers the same actions in the Day list as in Tasks.
        assert_eq!(
            menu_rows(window),
            [
                "Open note",
                "Toggle task",
                "Set due date…",
                "Clear due date"
            ]
        );
        let mut menu = window.within("calendar-day-task-0");
        let toggle = menu
            .find_all_by_role(Role::MenuItem)
            .into_iter()
            .find(|row| row.label() == Some("Toggle task"))
            .and_then(|row| row.path().last().cloned())
            .expect("Toggle task item");
        menu.click(toggle, cx);
    })
    .expect("toggle from the row menu");
    cx.run_until_parked();

    assert!(
        fs::read_to_string(&tasks)
            .expect("tasks")
            .contains("- [x] today task"),
        "the row menu toggles the source note"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_some());
    })
    .expect("stay on the calendar");
    assert_eq!(cx.update(|cx| shell.read(cx).pane), SidebarPane::Calendar);
}

#[gpui_kit::test]
fn narrow_calendar_day_list_gives_the_title_the_row(cx: &mut TestAppContext) {
    let (temp, today) = calendar_task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    shell.update(cx, |shell, cx| {
        shell.set_sidebar_width(SIDEBAR_MIN_WIDTH, cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-day-task-0").label(),
            Some("[ ] today task")
        );
        // The header drops the Today/Tomorrow prefix that would push it past
        // the narrow edge; the counts keep their place after the date.
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(
            header.starts_with(&calendar_view::day_date(today)),
            "{header:?}"
        );
        assert!(!header.contains("Today"), "{header:?}");
        assert!(header.contains("2 open tasks"), "{header:?}");
    })
    .expect("narrow day list");
}

#[gpui_kit::test]
fn a_multi_day_event_renders_on_every_covered_day(cx: &mut TestAppContext) {
    let today = jiff::ZonedDateTime::now().date();
    let next = today.tomorrow().expect("tomorrow");
    let after = next.tomorrow().expect("day after tomorrow");
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:offsite\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nDTEND;VALUE=DATE:{after}\r\n\
             SUMMARY:Offsite\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
            after = after.strftime("%Y%m%d"),
        ),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(format!("calendar-event-{today}-0")).label(),
            Some("Offsite")
        );
        assert_eq!(
            window.find(format!("calendar-event-{next}-0")).label(),
            Some("↳ Offsite")
        );
        assert!(
            window
                .try_find(format!("calendar-event-{after}-0"))
                .is_none(),
            "the exclusive end day has no event"
        );

        // The Day list shows the full title on both covered days.
        assert_eq!(window.find("calendar-day-event-0").label(), Some("Offsite"));
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(window.find("calendar-day-event-0").label(), Some("Offsite"));
        window.press("right", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-day-event-0").is_none());
        assert_eq!(
            window.find("calendar-day-empty").label(),
            Some("Nothing on this day")
        );

        // The week grid agrees with the month grid.
        window.press("t", cx);
        window.press("w", cx);
        window.render_frame(cx);
        // Start day: the week pill and the Day list row; continuation: week only.
        assert_eq!(window.find_all_by_label("Offsite").len(), 2);
        assert_eq!(window.find_all_by_label("↳ Offsite").len(), 1);
        assert_eq!(
            shell.read(cx).calendar.as_ref().map(|view| view.span),
            Some(CalendarSpan::Week)
        );
    })
    .expect("multi-day span");
}

#[gpui_kit::test]
fn calendar_day_empty_state_covers_tasks_and_events(cx: &mut TestAppContext) {
    let (temp, today) = calendar_task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let empty = today
            .checked_add(jiff::Span::new().days(3))
            .expect("empty day");
        shell.update(cx, |shell, cx| shell.select_calendar_day(empty, cx));
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-day-empty").label(),
            Some("Nothing on this day")
        );
        let header = calendar_view::day_label(empty, today);
        assert_eq!(
            window.find("calendar-day-header").label(),
            Some(header.as_str()),
            "an empty day names only the day"
        );
    })
    .expect("empty day");
}

#[gpui_kit::test]
fn calendar_reentry_reloads_tasks_from_disk(cx: &mut TestAppContext) {
    let (temp, today) = calendar_task_fixture();
    let tasks = temp.path().join("tasks.md");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    // Write behind the pane's back, as an editor save in the Notes pane would.
    write(
        &tasks,
        &format!(
            "- [ ] added later 📅 {today}\n\
             - [ ] today task 📅 {today}\n\
             - [ ] second task 📅 {today}\n\
             - [x] done task 📅 {today}\n\
             - [ ] tomorrow task 📅 {}\n",
            today.tomorrow().expect("tomorrow")
        ),
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-notes", cx);
        window.render_frame(cx);
        window.click("tab-calendar", cx);
    })
    .expect("leave and re-enter the calendar");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(header.contains("3 open tasks"), "{header:?}");
        assert!(
            window
                .find("calendar-day-task-0")
                .label()
                .is_some_and(|row| row.contains("added later")),
            "the newly written task is the first row"
        );
    })
    .expect("refreshed day list");
}

#[gpui_kit::test]
fn calendar_events_render_when_tasks_fail(cx: &mut TestAppContext) {
    let (temp, _today) = calendar_task_fixture();
    fs::write(temp.path().join("bad.md"), [0xff, 0xfe]).expect("invalid note");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let error = window.find("calendar-task-error");
        assert!(
            error.label().is_some_and(|error| error.contains("UTF-8")),
            "the task error is inline"
        );
        assert!(
            window.try_find("calendar-task-error-retry").is_some(),
            "the task error offers its retry like the calendar's own failure"
        );
        assert_eq!(
            window.find("calendar-day-event-0").label(),
            Some("Release day")
        );
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(header.contains("2 events"), "{header:?}");
        assert!(!header.contains("open task"), "{header:?}");
    })
    .expect("events survive a task failure");
}

#[gpui_kit::test]
fn calendar_tasks_render_when_events_fail(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let today = jiff::ZonedDateTime::now().date();
    write(
        &temp.path().join("tasks.md"),
        &format!("- [ ] today task 📅 {today}\n"),
    );
    write(&temp.path().join("calendar"), "not a directory");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-sidebar-error").is_some());
        assert_eq!(
            window.find("calendar-day-task-0").label(),
            Some("[ ] today task - tasks")
        );
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(header.contains("1 open task"), "{header:?}");
    })
    .expect("tasks survive an event failure");
}

#[gpui_kit::test]
fn top_bar_and_sidebar_rail_open_the_note_prompts(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let bar = window.find("top-bar").bounds().center().x;
        let jump = window.find("top-bar-jump").bounds().center().x;
        assert!(
            (jump - bar).abs() <= px(1.),
            "Go to note is centred in the top bar"
        );
        window.click("top-bar-jump", cx);
        window.render_frame(cx);
        assert!(window.try_find("palette").is_some());
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::Notes)
        );
        window.press("escape", cx);
        window.render_frame(cx);

        window.click("rail-new-note-button", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewNote)
        );
        window.press("escape", cx);
    })
    .expect("note prompts");
}

#[gpui_kit::test]
fn palette_navigates_to_the_calendar_and_starts_an_event(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let run = |handle: AnyWindowHandle, query: &str, cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            shell.update(cx, |shell, cx| {
                if let Some(palette) = &shell.palette {
                    palette
                        .state
                        .update(cx, |state, cx| state.set_query(query, window, cx));
                }
            });
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("run palette command");
        cx.run_until_parked();
    };

    run(handle, "go to calendar", cx);
    assert_eq!(cx.update(|cx| shell.read(cx).pane), SidebarPane::Calendar);

    run(handle, "new calendar event", cx);
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.pane, SidebarPane::Calendar);
        assert!(shell.calendar_editor.is_some());
    });
}

#[gpui_kit::test]
fn status_bar_reports_the_caret_line_and_column(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("status-caret").label(),
            Some("Line 4, column 7")
        );
    })
    .expect("caret status");
}

#[gpui_kit::test]
fn calendar_missing_folder_and_bad_resource_are_visible(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let empty = window
            .find("calendar-empty")
            .label()
            .expect("empty label")
            .to_owned();
        assert!(empty.contains("No events yet"), "{empty}");
        // The empty state offers the first event, not a folder chore.
        assert!(window.try_find("calendar-empty-new").is_some());
    })
    .expect("missing calendar folder");

    write(&temp.path().join("calendar/bad.ics"), "not a calendar");
    // Anchor the event to today so the month view does not age out of the fixture.
    let today = jiff::ZonedDateTime::now().date().strftime("%Y%m%d");
    write(
        &temp.path().join("calendar/good.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:good\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Good event\r\n\
                 END:VEVENT\r\nEND:VCALENDAR\r\n"
        ),
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("r", cx);
    })
    .expect("reload calendar");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let warning = window
            .find("calendar-warning")
            .label()
            .expect("warning label")
            .to_owned();
        assert!(warning.contains("bad.ics"), "{warning}");
        assert_eq!(window.find_all_by_label("Good event").len(), 2);

        // Escape leaves the calendar pane for the note behind it.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_none());
        assert!(window.try_find("note-editor").is_some());
    })
    .expect("warning and good sibling");
}

/// A vault whose `calendar/` exists but holds no event shows the calendar's
/// empty state, not a month of blank cells waiting for content.
#[gpui_kit::test]
fn calendar_with_an_empty_folder_shows_the_empty_state(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    fs::create_dir_all(temp.path().join("calendar")).expect("calendar folder");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-month-grid").is_none());
        let empty = window
            .find("calendar-empty")
            .label()
            .expect("empty label")
            .to_owned();
        assert!(empty.contains("No events yet"), "{empty}");
        assert!(window.try_find("calendar-empty-new").is_some());
    })
    .expect("empty calendar folder");
}

#[gpui_kit::test]
fn calendar_editor_creates_edits_and_deletes_events(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let today = jiff::ZonedDateTime::now().date();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    // n opens a new event on the selected day; Enter saves it.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        assert!(window.try_find("calendar-editor-delete").is_none());
        assert!(window.try_find("calendar-editor-series").is_none());
        let form = window.find("calendar-editor").bounds();
        let cancel = window.find("calendar-editor-cancel").bounds();
        let save = window.find("calendar-editor-save").bounds();
        assert!(
            cancel.right() < save.left(),
            "Save sits at the trailing edge"
        );
        let trailing = form.right() - px(16.);
        assert!(
            save.right() >= trailing - px(1.) && save.right() <= trailing + px(1.),
            "the primary result ends at the form's padding edge"
        );
        let title = window.find("calendar-editor-title").bounds();
        let date = window.find("calendar-editor-date").bounds();
        let time = window.find("calendar-editor-time").bounds();
        let categories = window.find("calendar-editor-categories").bounds();
        let link = window.find("calendar-editor-link").bounds();
        for (name, field) in [
            ("date", date),
            ("time", time),
            ("categories", categories),
            ("link", link),
        ] {
            assert_eq!(
                field.size.height, title.size.height,
                "{name} has the same field height as the title"
            );
        }
        assert_eq!(date.bottom(), time.bottom(), "paired fields end together");
        assert_eq!(
            categories.bottom(),
            link.bottom(),
            "paired fields end together"
        );
        // A narrow content pane stacks each pair instead of letting a wrapped
        // label push one control out of line.
        shell.update(cx, |shell, cx| {
            shell.set_sidebar_width(SIDEBAR_MAX_WIDTH, cx)
        });
        window.render_frame(cx);
        let date = window.find("calendar-editor-date").bounds();
        let time = window.find("calendar-editor-time").bounds();
        let categories = window.find("calendar-editor-categories").bounds();
        let link = window.find("calendar-editor-link").bounds();
        assert!(
            time.top() > date.bottom(),
            "the time field wraps below the date"
        );
        assert!(
            link.top() > categories.bottom(),
            "the link field wraps below the categories"
        );
        assert_eq!(date.left(), time.left(), "stacked fields share a column");
        assert_eq!(date.right(), time.right(), "stacked fields share a width");
        shell.update(cx, |shell, cx| shell.set_sidebar_width(SIDEBAR_WIDTH, cx));
        window.render_frame(cx);
        window.input("New event", cx);
        window.press("enter", cx);
    })
    .expect("create event");
    cx.run_until_parked();

    let created = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar dir")
        .map(|entry| entry.expect("entry").path())
        .find(|path| fs::read_to_string(path).is_ok_and(|text| text.contains("SUMMARY:New event")))
        .expect("created event file");
    let created_text = fs::read_to_string(&created).expect("created text");
    assert!(
        created_text.contains(&format!("DTSTART;VALUE=DATE:{}", today.strftime("%Y%m%d"))),
        "{created_text}"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_none());
        assert!(window.try_find("calendar-day-event-0").is_some());
        assert!(
            window
                .try_find(format!("calendar-event-{today}-0"))
                .is_some()
        );

        // The new all-day event sorts first on today's cell; clicking edits it.
        window.click(format!("calendar-event-{today}-0"), cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        assert!(window.try_find("calendar-editor-delete").is_some());
        let form = window.find("calendar-editor").bounds();
        let delete = window.find("calendar-editor-delete").bounds();
        let cancel = window.find("calendar-editor-cancel").bounds();
        let save = window.find("calendar-editor-save").bounds();
        let leading = form.left() + px(16.);
        assert!(
            delete.left() >= leading - px(1.) && delete.left() <= leading + px(1.),
            "Delete starts at the footer's leading edge"
        );
        assert!(
            delete.right() < cancel.left(),
            "Cancel follows the destructive result"
        );
        assert!(
            cancel.right() < save.left(),
            "Save sits at the trailing edge"
        );
        let trailing = form.right() - px(16.);
        assert!(
            save.right() >= trailing - px(1.) && save.right() <= trailing + px(1.),
            "the primary result ends at the form's padding edge"
        );
        window.press("ctrl-a", cx);
        window.input("Renamed", cx);
        window.press("enter", cx);
    })
    .expect("edit event");
    cx.run_until_parked();

    let renamed_text = fs::read_to_string(&created).expect("edited text");
    assert!(renamed_text.contains("SUMMARY:Renamed"), "{renamed_text}");
    assert!(!renamed_text.contains("SUMMARY:New event"));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Renamed").len(), 2);

        // The renamed event is now the only row in today's cell.
        window.click(format!("calendar-event-{today}-0"), cx);
        window.render_frame(cx);
        window.click("calendar-editor-delete", cx);
    })
    .expect("delete event");
    cx.run_until_parked();
    assert!(!created.exists());

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_none());
        assert_eq!(window.find_all_by_label("Renamed").len(), 0);
    })
    .expect("deleted event gone");
    cx.update(|cx| {
        assert!(shell.read(cx).calendar_editor.is_none());
    });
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

#[gpui_kit::test]
fn event_links_validate_against_vault_paths(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Uni/CS101/lecture.md"), "# Lecture\n");
    write(&temp.path().join("Uni/notes/readme.txt"), "text\n");
    write(&temp.path().join(".gitignore"), "ignored.md\n");
    write(&temp.path().join("ignored.md"), "# Ignored\n");
    let (_, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(
            shell.event_link("Uni/CS101/lecture").expect("note"),
            Some("Uni/CS101/lecture.md".to_owned())
        );
        assert_eq!(
            shell.event_link("Uni/CS101").expect("folder"),
            Some("Uni/CS101".to_owned())
        );
        assert_eq!(shell.event_link("  ").expect("empty"), None);
        assert!(shell.event_link("/etc/passwd").is_err());
        assert!(shell.event_link("../escape.md").is_err());
        assert!(shell.event_link("Uni\\CS101").is_err());
        assert!(
            shell.event_link("ignored").is_err(),
            "a note outside the vault list is not a target"
        );
        assert!(shell.event_link("Uni/notes/readme.txt").is_err());
    });
}

#[gpui_kit::test]
fn event_link_picker_groups_projects_open_notes_then_the_vault(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    write(&temp.path().join("beta.md"), "# Beta\n");
    write(&temp.path().join("Sic/_project.md"), "# Sic\n");
    let (_, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        let groups = shell.link_choices(None);
        let titles: Vec<_> = groups.iter().map(|group| group.title.to_string()).collect();
        assert_eq!(titles, ["Projects", "Open notes", "All notes"]);
        assert_eq!(groups[0].items, ["Sic"]);
        let active = shell
            .active
            .and_then(|index| shell.tabs.get(index))
            .map(|tab| tab.path.clone())
            .expect("an active tab");
        assert_eq!(groups[1].items.len(), 1);
        assert_eq!(groups[1].items[0], active);
        assert!(
            groups[2].items.contains(&"beta.md".to_owned()),
            "{:?}",
            groups[2].items
        );
        assert!(!groups[2].items.contains(&active));

        // A link whose note is gone stays selectable instead of being dropped.
        let stale = shell.link_choices(Some("Missing.md"));
        assert_eq!(stale[0].title.to_string(), "Current link");
        assert_eq!(stale[0].items, ["Missing.md"]);
    });
}

#[gpui_kit::test]
fn calendar_form_creates_categories_and_filters_events(cx: &mut TestAppContext) {
    let today = jiff::ZonedDateTime::now().date();
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:lecture\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Lecture event\r\n\
             CATEGORIES:Lecture\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:lab\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Lab event\r\n\
             CATEGORIES:Lab\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
        ),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!window.find_all_by_label("Lecture event").is_empty());
        assert!(!window.find_all_by_label("Lab event").is_empty());
        assert!(window.try_find("calendar-category-filter").is_some());
        assert_eq!(
            window.find("calendar-day-event-categories-0").label(),
            Some("Lab")
        );

        shell.update(cx, |shell, cx| {
            shell.set_calendar_category(Some("Lecture".to_owned()), cx)
        });
        window.render_frame(cx);
        assert!(!window.find_all_by_label("Lecture event").is_empty());
        assert!(window.find_all_by_label("Lab event").is_empty());

        shell.update(cx, |shell, cx| shell.set_calendar_category(None, cx));
        window.render_frame(cx);
        assert!(!window.find_all_by_label("Lab event").is_empty());

        window.press("n", cx);
        window.input("Categorized", cx);
        let categories = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("editor")
            .categories
            .clone();
        categories.update(cx, |state, cx| state.focus(window, cx));
        window.input("Lecture, Lecture, Lab", cx);
        window.click("calendar-editor-save", cx);
    })
    .expect("create a categorized event");
    cx.run_until_parked();

    let created = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar dir")
        .map(|entry| entry.expect("entry").path())
        .find(|path| {
            fs::read_to_string(path).is_ok_and(|text| text.contains("SUMMARY:Categorized"))
        })
        .expect("created event");
    let text = fs::read_to_string(&created).expect("event text");
    assert!(text.contains("CATEGORIES:Lecture,Lab"), "{text}");
}

#[gpui_kit::test]
fn event_links_open_the_project_that_owns_a_nested_marker(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Uni/_project.md"), "# Uni\n");
    write(&temp.path().join("Uni/CS101/_project.md"), "# Nested\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // Before the project list loads, the disk fallback keeps the outermost marker.
    cx.update(|cx| {
        assert_eq!(
            shell.read(cx).nearest_project_folder("Uni/CS101/notes"),
            Some("Uni".to_owned()),
            "the loader ignores the nested marker, so the ancestor owns the path"
        );
    });
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.load_projects(window, cx));
    })
    .expect("load projects");
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            shell.read(cx).nearest_project_folder("Uni/CS101/notes"),
            Some("Uni".to_owned()),
            "the loaded list has one valid project"
        );
    });
}

#[gpui_kit::test]
fn event_editor_picks_and_clears_a_link(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    write(
        &temp.path().join("Uni/2026-fall/CS101/lecture.md"),
        "# Lecture\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.input("Linked", cx);
        let link = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("editor")
            .link
            .clone();
        let value = "Uni/2026-fall/CS101/lecture.md".to_owned();
        link.update(cx, |state, cx| state.set_selected_value(&value, window, cx));
        window.click("calendar-editor-save", cx);
    })
    .expect("create linked event");
    cx.run_until_parked();

    let created = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar dir")
        .map(|entry| entry.expect("entry").path())
        .find(|path| fs::read_to_string(path).is_ok_and(|text| text.contains("SUMMARY:Linked")))
        .expect("created event");
    let text = fs::read_to_string(&created).expect("event text");
    assert!(
        text.contains("X-SIC-LINK:Uni/2026-fall/CS101/lecture.md"),
        "{text}"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("calendar-day-event-0", cx);
        window.render_frame(cx);
        let link = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("editor")
            .link
            .clone();
        assert_eq!(
            link.read(cx).selected_value().map(String::as_str),
            Some("Uni/2026-fall/CS101/lecture.md")
        );
        link.update(cx, |state, cx| state.set_selected_index(None, window, cx));
        window.click("calendar-editor-save", cx);
    })
    .expect("clear the link");
    cx.run_until_parked();
    let text = fs::read_to_string(&created).expect("event text");
    assert!(!text.contains("X-SIC-LINK"), "{text}");
}

#[gpui_kit::test]
fn day_list_link_chip_opens_the_note_or_project(cx: &mut TestAppContext) {
    let today = jiff::ZonedDateTime::now().date();
    let tomorrow = today.tomorrow().expect("tomorrow");
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("Uni/2026-fall/CS101/_project.md"),
        "# CS101\n",
    );
    write(
        &temp.path().join("Uni/2026-fall/CS101/lecture.md"),
        "# Lecture\n",
    );
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:note\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Lecture\r\n\
             X-SIC-LINK:Uni/2026-fall/CS101/lecture.md\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:project\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{tomorrow}\r\nSUMMARY:Course day\r\n\
             X-SIC-LINK:Uni/2026-fall/CS101\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
            tomorrow = tomorrow.strftime("%Y%m%d"),
        ),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-day-event-link-0").label(),
            Some("Open Uni/2026-fall/CS101/lecture.md")
        );
        window.click("calendar-day-event-link-0", cx);
    })
    .expect("open the linked note");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("Uni/2026-fall/CS101/lecture.md".to_owned())
    );
    assert!(!cx.update(|cx| shell.read(cx).is_dashboard_open()));

    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-day-event-link-0").label(),
            Some("Open Uni/2026-fall/CS101")
        );
        window.click("calendar-day-event-link-0", cx);
    })
    .expect("open the linked project");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| shell.read(cx).project_open.clone()),
        Some("Uni/2026-fall/CS101/_project.md".to_owned())
    );
    assert!(cx.update(|cx| shell.read(cx).calendar.is_none()));
}

#[gpui_kit::test]
fn a_missing_event_link_shows_a_notice(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_event_link("Missing.md", window, cx);
        });
        window.render_frame(cx);
        let notice = window
            .find("calendar-notice")
            .label()
            .expect("link notice")
            .to_owned();
        assert!(notice.contains("Link target not found"), "{notice}");
    })
    .expect("missing link notice");
}

#[gpui_kit::test]
fn event_link_open_reveals_a_plain_folder(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Uni/notes/readme.txt"), "text\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_event_link("Uni/notes", window, cx);
        });
    })
    .expect("reveal the folder");

    assert_eq!(
        cx.opened_url(),
        Some(file_url(&temp.path().join("Uni/notes")))
    );
    assert!(cx.update(|cx| {
        shell
            .read(cx)
            .calendar
            .as_ref()
            .expect("calendar")
            .notice
            .is_none()
    }));
}

#[gpui_kit::test]
fn event_link_open_refuses_paths_outside_the_vault(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        for link in ["/etc", "../outside", "Uni\\notes"] {
            shell.update(cx, |shell, cx| {
                shell.open_event_link(link, window, cx);
            });
            let notice = shell
                .read(cx)
                .calendar
                .as_ref()
                .expect("calendar")
                .notice
                .clone();
            assert_eq!(notice, Some(format!("Link target not found: {link}")));
        }
    })
    .expect("refuse outside links");
    assert!(cx.opened_url().is_none());
}

#[gpui_kit::test]
fn event_link_chip_refuses_while_the_form_is_open(cx: &mut TestAppContext) {
    let temp = event_link_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("calendar-day-event-0", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).calendar_editor.is_some());
        window.click("calendar-day-event-link-0", cx);
        window.render_frame(cx);
        let editor = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("the draft stays open");
        assert_eq!(
            editor.message.as_deref(),
            Some("Save or cancel the event first.")
        );
        assert!(
            shell
                .read(cx)
                .calendar
                .as_ref()
                .expect("calendar")
                .notice
                .is_none()
        );
    })
    .expect("refuse the link");
}

#[gpui_kit::test]
fn event_link_chip_prompts_instead_of_reporting_a_missing_note(cx: &mut TestAppContext) {
    let temp = event_link_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "dirty", cx);
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("calendar-day-event-link-0", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
    })
    .expect("replace prompt");

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.pending_replace.is_some());
        assert!(
            shell.calendar.as_ref().expect("calendar").notice.is_none(),
            "a prompt is not a missing target"
        );
    });
}

#[gpui_kit::test]
fn the_event_editor_marks_a_series(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        assert!(
            window.try_find("calendar-editor-series").is_none(),
            "a one-off has no series line"
        );
        window.click("calendar-editor-cancel", cx);
        window.render_frame(cx);
        window.press("right", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-editor-series").label(),
            Some("Series - only the stored occurrence is shown")
        );
    })
    .expect("series line");
}

#[gpui_kit::test]
fn calendar_editor_validates_and_creates_the_missing_folder(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-empty").is_some());
        window.press("n", cx);
        window.render_frame(cx);
        window.input("First event", cx);

        // Put bad text in the date field; saving keeps the overlay open.
        let date = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("editor")
            .date
            .clone();
        shell.update(cx, |_, cx| {
            date.update(cx, |state, cx| state.focus(window, cx));
        });
        window.render_frame(cx);
        window.press("ctrl-a", cx);
        window.input("2026-13-40", cx);
        let typed = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("editor")
            .date
            .read(cx)
            .value()
            .to_string();
        assert_eq!(typed, "2026-13-40");
        window.click("calendar-editor-save", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("validation message")
            .to_owned();
        assert!(message.contains("YYYY-MM-DD"), "{message}");
    })
    .expect("invalid date");
    assert!(!temp.path().join("calendar").exists());

    // Escape cancels; a fresh form then creates the folder on save.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_none());
        window.press("n", cx);
        window.render_frame(cx);
        window.input("First event", cx);
        window.press("enter", cx);
    })
    .expect("valid event");
    cx.run_until_parked();

    assert!(temp.path().join("calendar").is_dir());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("First event").len(), 2);
    })
    .expect("event rendered");
}

#[gpui_kit::test]
fn calendar_import_and_export_use_typed_paths_without_overwriting(cx: &mut TestAppContext) {
    let (temp, today, _) = calendar_fixture();
    let source_dir = tempfile::tempdir().expect("source dir");
    let source = source_dir.path().join("incoming.ics");
    write(
        &source,
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:imported\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART;VALUE=DATE:{}\r\nSUMMARY:Imported event\r\nEND:VEVENT\r\n\
                 END:VCALENDAR\r\n",
            today.strftime("%Y%m%d")
        ),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    // The next prompt takes the ICS path.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("Import", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open import prompt");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input(source.to_str().expect("source path"), cx);
        window.press("enter", cx);
    })
    .expect("import from palette");
    cx.run_until_parked();

    assert!(temp.path().join("calendar/imported.ics").is_file());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find_all_by_label("Imported event").len(), 2);
        let notice = window
            .find("calendar-notice")
            .label()
            .expect("notice")
            .to_owned();
        assert!(notice.contains("Imported 1 item"), "notice was {notice:?}");
    })
    .expect("imported event shown");

    // `e` opens the export prompt; the destination is written once.
    let export = temp.path().join("export.ics");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("e", cx);
    })
    .expect("open export prompt");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input(export.to_str().expect("export path"), cx);
        window.press("enter", cx);
    })
    .expect("export from calendar key");
    cx.run_until_parked();

    let written = fs::read_to_string(&export).expect("exported file");
    assert!(written.contains("SUMMARY:Imported event"), "{written}");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let notice = window
            .find("calendar-notice")
            .label()
            .expect("notice")
            .to_owned();
        assert!(notice.contains("Exported 6 items"), "notice was {notice:?}");
    })
    .expect("export notice");

    // A second export to the same path is refused and the file stays as it was.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("e", cx);
    })
    .expect("open refused export prompt");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input(export.to_str().expect("export path"), cx);
        window.press("enter", cx);
    })
    .expect("submit refused export");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window
            .find("ics-message")
            .label()
            .expect("export error")
            .to_owned();
        assert!(
            message.contains("already exists"),
            "message was {message:?}"
        );
        assert!(window.try_find("palette").is_some());
    })
    .expect("refused overwrite");
    assert_eq!(fs::read_to_string(&export).expect("exported file"), written);
}

#[gpui_kit::test]
fn task_pane_capture_action_opens_the_prompt(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("task-capture").is_some());
        window.click("task-capture", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::Capture)
        );
        window.press("escape", cx);
    })
    .expect("capture from the task pane");
}

#[gpui_kit::test]
fn tasks_by_due_groups_tasks_and_opens_notes(cx: &mut TestAppContext) {
    let (temp, today, _tomorrow, later) = due_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_due_pane(handle, cx);

    let today_date = today.parse::<jiff::civil::Date>().expect("today");
    let yesterday = today_date.yesterday().expect("yesterday");
    let later_label = calendar_view::day_label(
        later.parse::<jiff::civil::Date>().expect("later"),
        today_date,
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(window.find("tab-tasks").selected(), Some(true));
        assert_eq!(window.find("tab-notes").selected(), Some(false));
        assert_eq!(window.find("task-group-overdue").label(), Some("Overdue"));
        assert_eq!(window.find("task-group-today").label(), Some("Today"));
        assert_eq!(window.find("task-group-tomorrow").label(), Some("Tomorrow"));
        assert_eq!(
            window.find(format!("task-group-{later}")).label(),
            Some(later_label.as_str())
        );
        assert_eq!(
            window.find("task-group-no-due").label(),
            Some("No due date")
        );
        let overdue_task = format!(
            "[ ] overdue task - {} {}",
            yesterday.day(),
            yesterday.strftime("%b")
        );
        assert_eq!(window.find("task-0").label(), Some(overdue_task.as_str()));
        assert_eq!(
            window.find("task-1").label(),
            Some("[ ] today task - alpha")
        );
        assert_eq!(
            window.find("task-2").label(),
            Some("[ ] tomorrow task - beta")
        );
        assert_eq!(window.find("task-3").label(), Some("[ ] later task - beta"));
        assert_eq!(
            window.find("task-4").label(),
            Some("[ ] no due task - beta")
        );
        assert!(window.try_find("task-5").is_none(), "done task is hidden");
        assert!(
            window.try_find("task-6").is_none(),
            "cancelled task is hidden"
        );
        assert_eq!(window.find("task-0").selected(), Some(true));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("5 open tasks"), "status was {status:?}");

        window.press("down", cx);
        assert_eq!(window.find("task-1").selected(), Some(true));
        window.press("down", cx);
        assert_eq!(window.find("task-2").selected(), Some(true));
        window.press("end", cx);
        assert_eq!(window.find("task-4").selected(), Some(true));
        window.press("up", cx);
        assert_eq!(window.find("task-3").selected(), Some(true));
        window.press("home", cx);
        assert_eq!(window.find("task-0").selected(), Some(true));
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .expect("by due navigation");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert_eq!(window.find("tab-notes").selected(), Some(true));
    })
    .expect("opened due note");
}

#[gpui_kit::test]
fn by_due_toggle_removes_the_done_task_and_keeps_selection_visible(cx: &mut TestAppContext) {
    let (temp, _, _, _) = due_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_due_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        assert_eq!(window.find("task-1").selected(), Some(true));
        window.press("space", cx);
    })
    .expect("toggle today task");
    cx.run_until_parked();

    let text = fs::read_to_string(&alpha).expect("toggled alpha");
    assert!(text.contains("- [x] today task"));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("task-group-today").is_none(),
            "today group should be empty"
        );
        assert_eq!(window.find("task-1").selected(), Some(true));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("4 open tasks"), "status was {status:?}");
    })
    .expect("by due refreshed");
}

#[gpui_kit::test]
fn by_due_refreshes_after_capture(cx: &mut TestAppContext) {
    let (temp, _, _, _) = due_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_due_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.input("captured task", cx);
        window.press("enter", cx);
    })
    .expect("capture from by due");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let labels: Vec<String> = (0..7)
            .filter_map(|index| {
                window
                    .try_find(format!("task-{index}"))
                    .and_then(|row| row.label().map(str::to_owned))
            })
            .collect();
        assert!(
            labels.iter().any(|label| label == "[ ] captured task"),
            "captured task missing from {labels:?}"
        );
        assert_eq!(
            window.find("task-group-no-due").label(),
            Some("No due date")
        );
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 open tasks"), "status was {status:?}");
    })
    .expect("captured task in by due");
}

#[gpui_kit::test]
fn by_due_refreshes_after_saving_the_open_note(cx: &mut TestAppContext) {
    let (temp, today, _, _) = due_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, &format!("- [ ] saved task 📅 {today}"), cx);
    open_due_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("5 open tasks"), "status was {status:?}");

        window.press("ctrl-s", cx);
    })
    .expect("save from by due");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let today_task = "[ ] saved task - alpha";
        let labels: Vec<String> = (0..8)
            .filter_map(|index| {
                window
                    .try_find(format!("task-{index}"))
                    .and_then(|row| row.label().map(str::to_owned))
            })
            .collect();
        assert!(
            labels.iter().any(|label| label == today_task),
            "saved task missing from {labels:?}"
        );
        assert_eq!(window.find("task-group-today").label(), Some("Today"));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 open tasks"), "status was {status:?}");
    })
    .expect("saved task in by due");
}

#[gpui_kit::test]
fn sidebar_escape_returns_to_notes_and_hints_are_gone(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pane-hint").is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(window.find("tab-notes").selected(), Some(true));
        assert!(window.try_find("pane-hint").is_none());
    })
    .expect("escape from tasks");
}

#[gpui_kit::test]
fn tasks_tab_lists_open_tasks_first_with_metadata(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(window.find("tab-tasks").selected(), Some(true));
        assert_eq!(window.find("tab-notes").selected(), Some(false));
        assert_eq!(
            window.find("task-0").label(),
            Some("[ ] alpha task - 20 Nov")
        );
        assert_eq!(window.find("task-1").label(), Some("[ ] later task - high"));
        assert_eq!(
            window.find("task-2").label(),
            Some("[ ] beta task - sched 21 Nov")
        );
        assert_eq!(
            window.find("task-3").label(),
            Some("[x] done task - 19 Nov")
        );
        assert_eq!(window.find("task-0").selected(), Some(true));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("3 open tasks"), "status was {status:?}");
    })
    .expect("render tasks");
}

#[gpui_kit::test]
fn narrow_tasks_pane_gives_the_title_the_row(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    shell.update(cx, |shell, cx| {
        shell.set_sidebar_width(SIDEBAR_MIN_WIDTH, cx);
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("task-0").label(), Some("[ ] alpha task"));
        assert_eq!(window.find("task-1").label(), Some("[ ] later task"));
        // A section header stays on one line instead of wrapping into its row.
        assert_eq!(
            window.find("task-group-no-project").label(),
            Some("No project - 3 open")
        );
    })
    .expect("narrow tasks");
}

#[gpui_kit::test]
fn task_keys_open_the_source_note(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("end", cx);
        assert_eq!(window.find("task-3").selected(), Some(true));
        window.press("home", cx);
        window.press("down", cx);
        window.press("down", cx);
        assert_eq!(window.find("task-2").selected(), Some(true));
        window.press("enter", cx);
    })
    .expect("navigate tasks");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert_eq!(window.find("note-1").selected(), Some(true));
        assert_eq!(window.find("tab-notes").selected(), Some(true));
        assert!(window.try_find("task-list").is_none());
    })
    .expect("open task note");
}

#[gpui_kit::test]
fn space_toggles_a_task_in_a_closed_note_and_back(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let beta = temp.path().join("folder/beta.md");
    let original = fs::read_to_string(&beta).expect("beta fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.press("down", cx);
        assert_eq!(window.find("task-2").selected(), Some(true));
        window.press("space", cx);
    })
    .expect("toggle beta");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(&beta).expect("toggled beta"),
        "- [x] beta task ⏳ 2026-11-21 repo: sic follow-up: #42\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The open alpha note is untouched and stays clean.
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert_eq!(
            window.find("task-3").label(),
            Some("[x] beta task - sched 21 Nov")
        );
        window.press("end", cx);
        window.press("space", cx);
    })
    .expect("toggle beta back");
    cx.run_until_parked();

    assert_eq!(fs::read_to_string(&beta).expect("restored beta"), original);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-2").label(),
            Some("[ ] beta task - sched 21 Nov")
        );
    })
    .expect("beta open again");
}

#[gpui_kit::test]
fn toggling_the_open_note_updates_the_editor_without_dirtying_it(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("space", cx);
    })
    .expect("toggle alpha");
    cx.run_until_parked();

    let expected = "# Alpha\n\n- [x] alpha task 📅 2026-11-20 project: app\n\
                        - [x] done task 📅 2026-11-19\n\
                        - [ ] later task ⏫\n";
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("toggled alpha"),
        expected
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(editor_value(shell.read(cx), cx), expected);
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean editor");
    let (_, content) = cx.update(|cx| loaded_note(shell.read(cx)));
    assert_eq!(
        content,
        Vault::open(temp.path())
            .expect("open fixture")
            .read_note("alpha.md")
            .expect("read toggled note")
    );
}

#[gpui_kit::test]
fn toggling_a_task_in_a_dirty_note_is_refused(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let original = fs::read_to_string(temp.path().join("alpha.md")).expect("alpha fixture");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("space", cx);
    })
    .expect("refused toggle");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("unsaved alpha"),
        original
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-message").label(),
            Some(UNSAVED_TASK_TOGGLE)
        );
        assert_eq!(window.find("task-0").selected(), Some(true));
    })
    .expect("refusal shown");
}

#[gpui_kit::test]
fn a_stale_task_row_writes_nothing_and_refreshes(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);
    write(&temp.path().join("alpha.md"), "changed outside\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("space", cx);
    })
    .expect("stale toggle");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("external alpha"),
        "changed outside\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window.find("task-message");
        assert_eq!(message.label(), Some(STALE_TASK));
        // The refresh dropped alpha's tasks; only beta's task remains.
        assert_eq!(
            window.find("task-0").label(),
            Some("[ ] beta task - sched 21 Nov")
        );
        assert!(window.try_find("task-1").is_none());
    })
    .expect("stale row refreshed");
}

#[gpui_kit::test]
fn quick_capture_creates_inbox_and_appends_in_order(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("empty vault");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let inbox = temp.path().join("Inbox.md");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.input("discard me", cx);
        window.press("escape", cx);
    })
    .expect("cancel capture");
    cx.run_until_parked();
    assert!(!inbox.exists(), "Escape must write nothing");

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-n", cx);
        window.press("enter", cx);
    })
    .expect("empty capture");
    cx.run_until_parked();
    assert!(!inbox.exists(), "empty title must write nothing");

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-n", cx);
        window.input("buy milk 📅 2026-12-01", cx);
        window.press("enter", cx);
    })
    .expect("first capture");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(&inbox).expect("inbox"),
        "- [ ] buy milk 📅 2026-12-01\n"
    );

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-n", cx);
        window.input("ship it", cx);
        window.press("enter", cx);
    })
    .expect("second capture");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(&inbox).expect("inbox"),
        "- [ ] buy milk 📅 2026-12-01\n- [ ] ship it\n"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-0").label(), Some("Inbox.md"));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("1 note"), "status was {status:?}");
    })
    .expect("inbox listed");
}

#[gpui_kit::test]
fn quick_capture_refreshes_the_tasks_pane(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.input("captured task 📅 2026-12-02", cx);
        window.press("enter", cx);
    })
    .expect("capture task");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Inbox.md")).expect("inbox"),
        "- [ ] captured task 📅 2026-12-02\n"
    );
    let selected = cx.update(|cx| {
        let shell = shell.read(cx);
        shell
            .vault
            .as_ref()
            .and_then(|view| view.selected_path().map(str::to_owned))
    });
    assert_eq!(selected.as_deref(), Some("alpha.md"));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let labels: Vec<String> = (0..5)
            .filter_map(|index| {
                window
                    .try_find(format!("task-{index}"))
                    .and_then(|row| row.label().map(str::to_owned))
            })
            .collect();
        assert!(
            labels
                .iter()
                .any(|label| label == "[ ] captured task - 2 Dec"),
            "captured task missing from {labels:?}"
        );
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("4 open tasks"), "status was {status:?}");
    })
    .expect("captured task listed");
}

#[gpui_kit::test]
fn quick_capture_refuses_a_dirty_inbox_and_updates_a_clean_one(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let inbox = temp.path().join("Inbox.md");
    write(&inbox, "# Inbox\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.input("late", cx);
        window.press("enter", cx);
    })
    .expect("refused capture");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(&inbox).expect("dirty inbox"),
        "# Inbox\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("capture-message").label(),
            Some(UNSAVED_CAPTURE)
        );
        assert!(window.try_find("palette").is_some());
    })
    .expect("refusal stays in the prompt");

    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.press("ctrl-s", cx);
    })
    .expect("save inbox");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-n", cx);
        window.input("after save", cx);
        window.press("enter", cx);
    })
    .expect("capture after save");
    cx.run_until_parked();

    let saved = fs::read_to_string(&inbox).expect("updated inbox");
    assert_eq!(saved, "# Inbox\n!\n- [ ] after save\n");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(editor_value(shell.read(cx), cx), saved);
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean open inbox");
}

#[gpui_kit::test]
fn opening_a_task_with_an_unsaved_buffer_prompts(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("enter", cx);
    })
    .expect("open task with dirty buffer");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("replace-prompt").is_some());
        assert_eq!(window.find("tab-notes").selected(), Some(true));
    })
    .expect("prompted task switch");
}

#[gpui_kit::test]
fn empty_vault_has_no_tasks(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("empty vault");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("sidebar-empty").label(), Some("No tasks"));
        assert_eq!(window.find("task-group-project").selected(), Some(true));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("0 open tasks"), "status was {status:?}");
    })
    .expect("empty tasks");

    open_due_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-tasks").selected(), Some(true));
        assert_eq!(window.find("task-group-due").selected(), Some(true));
        assert_eq!(window.find("sidebar-empty").label(), Some("No open tasks"));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("0 open tasks"), "status was {status:?}");
    })
    .expect("empty due grouping");

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-projects").selected(), Some(true));
        assert_eq!(window.find("sidebar-empty").label(), Some("No projects"));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("0 projects"), "status was {status:?}");
    })
    .expect("empty projects");
}

#[gpui_kit::test]
fn empty_by_due_offers_the_closed_tasks(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "- [x] done task\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_due_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("sidebar-empty").label(), Some("No open tasks"));
        assert!(window.try_find("task-0").is_none(), "closed task hidden");
        window.click("task-show-all", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Project);
        assert_eq!(window.find("task-group-project").selected(), Some(true));
        assert_eq!(window.find("task-0").label(), Some("[x] done task - alpha"));
    })
    .expect("show all tasks");
}

#[gpui_kit::test]
fn projects_pane_lists_projects_and_reports_bad_files(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(window.find("tab-projects").selected(), Some(true));
        assert_eq!(window.find("project-0").label(), Some("Sic - 1 open"));
        assert!(
            window.try_find("project-1").is_none(),
            "no legacy project rows"
        );
        let error_row = window.find("project-error-0");
        let error = error_row.label().expect("project error label");
        assert!(error.contains("Projects/Broken/_project.md"), "{error:?}");
        assert!(error.contains("YAML"), "{error:?}");
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("1 project"), "status was {status:?}");

        window.press("enter", cx);
    })
    .expect("project page");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert!(window.try_find("project-dashboard").is_some());
        assert_eq!(window.find("project-title").label(), Some("Sic"));
        assert_eq!(window.find("project-path").label(), Some("Projects/Sic"));
        assert_eq!(
            window.find("project-tasks-heading").label(),
            Some("Tasks - 1 open")
        );
        assert!(
            window.try_find("project-events-heading").is_none(),
            "an empty events section takes no space"
        );
        assert!(
            window.try_find("project-owners").is_none(),
            "owners are gone"
        );
        assert!(
            window.try_find("project-milestone-0").is_none(),
            "milestones are gone"
        );
        assert_eq!(window.find("project-repo-path").label(), Some("repo"));
        assert!(
            window.try_find("project-repo-status").is_none(),
            "the page is a link, not a status surface"
        );
        assert!(window.try_find("project-repo-commit").is_none());
        assert_eq!(
            window.find("task-0").label(),
            Some("[ ] model task - due 2026-12-01 - alpha")
        );
        assert!(
            window.try_find("task-1").is_none(),
            "the closed task is not a row"
        );
        assert_eq!(window.find("task-0").selected(), Some(true));
        assert_eq!(
            window.find("project-closed-count").label(),
            Some("2 closed tasks")
        );
        assert!(
            window.try_find("project-note-0").is_none(),
            "the tree is the notes index; the page has no list"
        );
        assert!(window.try_find("project-open-repo").is_some());

        window.press("enter", cx);
    })
    .expect("project task");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("Projects/Sic/alpha.md")
        );
        assert_eq!(window.find("tab-notes").selected(), Some(true));
    })
    .expect("opened task note");
}

#[gpui_kit::test]
fn project_view_tab_refreshes_tasks_after_a_note_edit(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("project page");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("task note");
    cx.run_until_parked();

    let note = temp.path().join("Projects/Sic/alpha.md");
    let text = fs::read_to_string(&note).expect("task note");
    write(&note, &format!("{text}- [x] closed later\n"));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(1usize, cx);
    })
    .expect("project view tab");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("project-closed-count").label(),
            Some("3 closed tasks")
        );
    })
    .expect("refreshed project page");
}

#[gpui_kit::test]
fn a_type_project_note_is_an_ordinary_note(cx: &mut TestAppContext) {
    let temp = typed_project_note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("note-editor").is_some(),
            "it opens as a note"
        );
        assert!(window.try_find("project-dashboard").is_none());
    })
    .expect("ordinary note");

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("sidebar-empty").label(), Some("No projects"));
    })
    .expect("no project row");

    open_task_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-group-no-project").label(),
            Some("No project - 1 open")
        );
        assert_eq!(window.find("task-0").label(), Some("[ ] legacy task - Zed"));
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Project);
    })
    .expect("tasks group by folder");
}

#[gpui_kit::test]
fn lenses_never_change_the_project_surface(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open the project page");
    cx.run_until_parked();

    for pane in [
        SidebarPane::Notes,
        SidebarPane::Tasks,
        SidebarPane::Projects,
        SidebarPane::Links,
    ] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            shell.update(cx, |shell, cx| shell.select_pane(pane, window, cx));
            window.render_frame(cx);
            assert!(
                window.try_find("project-dashboard").is_some(),
                "{pane:?} hid the project page"
            );
            assert!(shell.read(cx).is_dashboard_open(), "{pane:?} closed it");
            assert_eq!(shell.read(cx).pane, pane);
        })
        .expect("lens switch");
        cx.run_until_parked();
    }

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).pane, SidebarPane::Notes);
        assert!(shell.read(cx).is_dashboard_open());
        assert!(window.try_find("project-dashboard").is_some());
    })
    .expect("escape keeps the project page");
}

#[gpui_kit::test]
fn project_folders_carry_a_tree_marker_and_open_from_the_menu(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("folder-Projects/Sic").label(),
            Some("Sic, project folder, repository")
        );
        assert_eq!(
            window.find("folder-Projects").label(),
            Some("Projects, folder"),
            "a plain folder has no marker"
        );
        window.right_click("folder-Projects/Sic", cx);
    })
    .expect("folder menu");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rows = menu_rows(window);
        assert!(rows.contains(&"Open project".to_owned()), "{rows:?}");
        assert!(!rows.contains(&"Use as project".to_owned()), "{rows:?}");
        let mut menu = window.within("folder-Projects/Sic");
        let open = menu
            .find_all_by_role(Role::MenuItem)
            .into_iter()
            .find(|row| row.label() == Some("Open project"))
            .and_then(|row| row.path().last().cloned())
            .expect("Open project item");
        menu.click(open, cx);
    })
    .expect("open project from the tree");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-dashboard").is_some());
        assert_eq!(window.find("project-title").label(), Some("Sic"));
        assert_eq!(shell.read(cx).pane, SidebarPane::Projects);
        assert!(shell.read(cx).is_dashboard_open());
    })
    .expect("project page from the tree");
}

#[gpui_kit::test]
fn project_page_title_opens_the_marker_and_tasks_act(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let alpha = temp.path().join("Projects/Sic/alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.click("project-title", cx);
    })
    .expect("open the marker");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("Projects/Sic/_project.md".to_owned())
    );

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.press("d", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("2026-12-15", window, cx));
            }
        });
        window.press("enter", cx);
    })
    .expect("set the page task due");
    cx.run_until_parked();
    assert!(
        fs::read_to_string(&alpha)
            .expect("alpha")
            .contains("- [ ] model task 📅 2026-12-15"),
        "the page row rewrote the source note"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("space", cx);
    })
    .expect("toggle from the page");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("project-closed-count").label(),
            Some("3 closed tasks")
        );
    })
    .expect("closed count follows");
}

#[gpui_kit::test]
fn open_repository_hands_the_resolved_path_to_the_os(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let expected = file_url(&temp.path().join("repo"));
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.click("project-open-repo", cx);
    })
    .expect("open the repository");
    cx.run_until_parked();

    assert_eq!(cx.opened_url().as_deref(), Some(expected.as_str()));
}

#[gpui_kit::test]
fn a_vanished_project_returns_to_the_list_with_a_message(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open the project page");
    cx.run_until_parked();

    fs::remove_dir_all(temp.path().join("Projects/Sic")).expect("delete the project");
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.load_projects(window, cx));
    })
    .expect("reload projects");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-dashboard").is_none());
        assert!(window.try_find("project-list").is_some());
        assert_eq!(
            window.find("project-message").label(),
            Some("Project not found")
        );
    })
    .expect("back on the list");
}

#[gpui_kit::test]
fn project_new_note_creates_at_the_folder_root(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.click("project-new-note", cx);
        window.render_frame(cx);
        window.input("design", cx);
        window.press("enter", cx);
    })
    .expect("create a project note");
    cx.run_until_parked();

    assert!(temp.path().join("Projects/Sic/design.md").is_file());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("Projects/Sic/design.md")
        );
        assert_eq!(window.find("tab-notes").selected(), Some(true));
    })
    .expect("the new note opens");
}

#[gpui_kit::test]
fn project_new_task_captures_into_the_project_inbox(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.click("project-new-task", cx);
        window.render_frame(cx);
        window.input("ship parser", cx);
        window.press("enter", cx);
    })
    .expect("capture a project task");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Projects/Sic/Inbox.md")).expect("inbox"),
        "- [ ] ship parser\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-dashboard").is_some());
        // Only the vault inbox hides its name; a per-folder Inbox.md is an ordinary note.
        assert_eq!(
            window.find("task-1").label(),
            Some("[ ] ship parser - Inbox")
        );
    })
    .expect("the task appears on the page");
}

#[gpui_kit::test]
fn project_page_lists_linked_events_and_prefills_new_event(cx: &mut TestAppContext) {
    let temp = project_event_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open the project");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let first = window
            .find("project-event-0")
            .label()
            .expect("first event")
            .to_owned();
        assert!(first.contains("Lecture"), "{first:?}");
        assert_eq!(
            window.find("project-events-heading").label(),
            Some("Events")
        );
        assert_eq!(window.find("project-tasks-heading").label(), Some("Tasks"));
        assert!(
            window.try_find("project-no-repo").is_some(),
            "a project without a repo keeps one link action"
        );
        assert!(window.try_find("project-link-repo").is_some());
        let second = window
            .find("project-event-1")
            .label()
            .expect("second event")
            .to_owned();
        assert!(second.contains("Project day"), "{second:?}");
        assert!(
            window.try_find("project-event-2").is_none(),
            "the other project and the past event are excluded"
        );
        window.click("project-event-0", cx);
    })
    .expect("open the linked event");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        let link = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("editor")
            .link
            .read(cx)
            .selected_value()
            .map(String::as_str)
            .unwrap_or_default()
            .to_owned();
        assert_eq!(link, "Projects/Sic/alpha.md");
        window.click("calendar-editor-cancel", cx);
    })
    .expect("the event editor opened at the calendar");
    cx.run_until_parked();

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("reopen the project");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("project-new-event", cx);
        window.render_frame(cx);
        let link = shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("new event editor")
            .link
            .read(cx)
            .selected_value()
            .map(String::as_str)
            .unwrap_or_default()
            .to_owned();
        assert_eq!(link, "Projects/Sic");
        window.input("Course kickoff", cx);
        window.press("enter", cx);
    })
    .expect("create the prefilled event");
    cx.run_until_parked();

    let created = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar dir")
        .map(|entry| entry.expect("entry").path())
        .filter_map(|path| fs::read_to_string(path).ok())
        .find(|text| text.contains("SUMMARY:Course kickoff"))
        .expect("created event");
    assert!(created.contains("X-SIC-LINK:Projects/Sic"), "{created}");
}

#[test]
fn duplicate_project_titles_show_the_folder_path() {
    let temp = tempfile::tempdir().expect("temp vault");
    for folder in ["A/One", "B/One"] {
        fs::create_dir_all(temp.path().join(folder)).expect("folder");
        fs::write(temp.path().join(folder).join("_project.md"), "# One\n").expect("marker");
    }
    let vault = Vault::open(temp.path()).expect("vault");
    let mut index = Index::open_in_memory().expect("index");
    index.rebuild(&vault).expect("rebuild");
    let list = app_projects::load(&vault, &index).expect("projects");
    let projects = Projects::new(list);

    assert_eq!(projects.len(), 2);
    assert_eq!(projects.row_path(0).as_deref(), Some("A/One"));
    assert_eq!(projects.row_path(1).as_deref(), Some("B/One"));
}

#[gpui_kit::test]
fn project_dashboard_opens_the_note_and_escape_returns(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        assert!(window.try_find("project-dashboard").is_some());
        window.press("e", cx);
    })
    .expect("open project note");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("Projects/Sic/_project.md")
        );
        assert_eq!(window.find("tab-notes").selected(), Some(true));
    })
    .expect("project note open");

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-projects").selected(), Some(true));
        assert!(window.try_find("project-list").is_some());
        window.press("enter", cx);
        assert!(window.try_find("project-dashboard").is_some());
        window.press("escape", cx);
    })
    .expect("escape dashboard");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-dashboard").is_none());
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("Projects/Sic/_project.md")
        );
        assert_eq!(window.find("tab-notes").selected(), Some(true));
    })
    .expect("returned to note");
}

#[gpui_kit::test]
fn project_actions_refuse_a_dirty_buffer(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "dirty", cx);
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.press("enter", cx);
    })
    .expect("dirty task open");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
        // A second open cannot stack a prompt behind the modal; cancel it first.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_none());
    })
    .expect("task prompt");

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.press("e", cx);
    })
    .expect("dirty note open");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
    })
    .expect("note prompt");
}

#[gpui_kit::test]
fn task_index_error_is_shown_and_notes_stay_usable(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "plain\n");
    fs::write(temp.path().join("bad.md"), [0xff, 0xfe]).expect("invalid note");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let error = window.find("task-error");
        let error = error.label().expect("task error");
        assert!(error.contains("UTF-8"), "error was {error:?}");
    })
    .expect("task error");

    open_due_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let error = window.find("task-error");
        let error = error.label().expect("task error");
        assert!(error.contains("UTF-8"), "error was {error:?}");
        assert_eq!(shell.read(cx).pane, SidebarPane::Tasks);
    })
    .expect("due grouping error");
}

#[gpui_kit::test]
fn quit_dialog_cancels_discards_and_saves_all_dirty_tabs(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let beta = temp.path().join("folder/beta.md");
    let alpha_on_disk = fs::read_to_string(&alpha).expect("alpha");
    let beta_on_disk = fs::read_to_string(&beta).expect("beta");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " one", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_with_modifiers(
            "note-1",
            Modifiers {
                control: true,
                ..Default::default()
            },
            cx,
        );
    })
    .expect("second dirty tab");
    cx.run_until_parked();
    append_to_editor(handle, " two", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        let prompt = window.find("quit-prompt");
        let label = prompt.label().expect("quit prompt text");
        assert!(label.contains("2 notes"), "{label:?}");
        assert!(label.contains("alpha.md"), "{label:?}");
        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
    })
    .expect("cancel quit");
    assert_eq!(
        fs::read_to_string(&alpha).expect("alpha"),
        alpha_on_disk,
        "cancel must not write"
    );
    assert_eq!(
        fs::read_to_string(&beta).expect("beta"),
        beta_on_disk,
        "cancel must not write"
    );

    // Escape must clear the guard, or no later quit could prompt again.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        assert!(window.try_find("quit-prompt").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("quit-prompt").is_none());
    })
    .expect("escape quit");
    assert!(!cx.update(|cx| shell.read(cx).quit_prompt_open));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        window.click("quit-discard", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
    })
    .expect("discard quit");
    assert_eq!(
        fs::read_to_string(&alpha).expect("alpha"),
        alpha_on_disk,
        "discard must not write"
    );
    assert_eq!(
        fs::read_to_string(&beta).expect("beta"),
        beta_on_disk,
        "discard must not write"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        window.click("quit-save", cx);
    })
    .expect("save and quit");
    cx.run_until_parked();
    assert!(!cx.update(|cx| shell.read(cx).quit_prompt_open));
    assert!(cx.update(|cx| shell.read(cx).tabs.iter().all(|tab| !tab.dirty)));
    assert!(fs::read_to_string(&alpha).expect("alpha").ends_with(" one"));
    assert!(fs::read_to_string(&beta).expect("beta").ends_with(" two"));
}

#[gpui_kit::test]
fn quit_dialog_save_conflict_keeps_the_app_on_the_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " quit", cx);
    write(&alpha, "changed elsewhere\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        window.click("quit-save", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("note-conflict").is_some());
        assert_eq!(shell.read(cx).tabs.len(), 1);
    })
    .expect("quit with a save conflict");
    assert_eq!(
        fs::read_to_string(&alpha).expect("disk note"),
        "changed elsewhere\n"
    );
}

#[gpui_kit::test]
fn deleting_a_multi_event_resource_is_refused(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        window.click("calendar-editor-delete", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("delete refusal")
            .to_owned();
        assert!(
            message.contains("more than one event or task"),
            "{message:?}"
        );
    })
    .expect("refused delete");
    cx.run_until_parked();

    let text = fs::read_to_string(temp.path().join("calendar/one.ics")).expect("resource");
    for summary in ["Release day", "Standup", "Hidden", "Weekly"] {
        assert!(text.contains(summary), "{summary:?} missing from {text}");
    }
}

#[gpui_kit::test]
fn editing_a_recurrence_exception_is_refused(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    write(
        &temp.path().join("calendar/recurring.ics"),
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:series\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:20261125T100000\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Series\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:series\r\nRECURRENCE-ID:20261202T100000\r\n\
             DTSTAMP:20260101T000000Z\r\nDTSTART:20261202T120000\r\n\
             SUMMARY:Moved\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.edit_calendar_event("recurring.ics", "series".to_owned(), window, cx);
        });
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_none());
    })
    .expect("refused edit");
    let message = cx.update(|cx| {
        shell
            .read(cx)
            .calendar
            .as_ref()
            .and_then(|view| view.message.clone())
            .expect("edit refusal")
    });
    assert!(message.contains("recurrence exceptions"), "{message:?}");
}

#[gpui_kit::test]
fn switching_panes_does_not_discard_an_event_draft(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.input("Draft", cx);
        window.press("ctrl-shift-b", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        assert!(shell.read(cx).calendar_editor.is_some());
        // The calendar owns the draft, so the pane stays on the calendar.
        assert_eq!(shell.read(cx).pane, SidebarPane::Calendar);
    })
    .expect("draft kept");
}

#[gpui_kit::test]
fn the_by_due_grouping_renders_only_the_rows_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let mut body = String::new();
    for task in 0..400 {
        body.push_str(&format!("- [ ] task {task} 📅 2026-12-09\n"));
    }
    write(&temp.path().join("due.md"), &body);
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_due_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("task-0").is_some(), "first row is in view");
        assert!(
            window.try_find("task-399").is_none(),
            "a row far below the viewport is not rendered"
        );
    })
    .expect("frame");
}

#[gpui_kit::test]
fn the_task_pane_renders_only_the_rows_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let mut body = String::new();
    for task in 0..400 {
        body.push_str(&format!("- [ ] task {task}\n"));
    }
    write(&temp.path().join("tasks.md"), &body);
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("task-0").is_some(), "first row is in view");
        assert!(
            window.try_find("task-399").is_none(),
            "a row far below the viewport is not rendered"
        );
    })
    .expect("frame");
}

// --- editor hardening (M8-016) ---

#[test]
fn preview_helpers_use_the_note_frontmatter_split_and_count_the_body() {
    // app-core sees a BOM'd block as frontmatter, so the preview must hide it too.
    let bom = "\u{feff}---\ntitle: Hidden\n---\n\n# Body\n";
    assert_eq!(preview_body(bom), "\n# Body\n");
    // Only rendered body lines count, not the envelope the preview strips.
    assert_eq!(preview_line_count("---\na: 1\n\nb: 2\n---\n\n# Body\n"), 1);
    // `...` does not close frontmatter anywhere else in the app; the preview agrees.
    assert_eq!(
        preview_body("---\ntitle: Hidden\n...\n# Body\n"),
        "---\ntitle: Hidden\n...\n# Body\n"
    );
}

#[gpui_kit::test]
fn reload_returns_focus_to_the_rebuilt_editor(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    write(&temp.path().join("alpha.md"), "changed elsewhere\n");
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-s", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_some());
        window.click("note-reload", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "reload must return focus to the rebuilt editor"
        );
    })
    .expect("reload keeps focus");
}

#[gpui_kit::test]
fn reload_keeps_open_dirty_tabs_and_a_deleted_file_is_a_conflict(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let beta = temp.path().join("folder/beta.md");
    let alpha_on_disk = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " kept", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_with_modifiers(
            "note-1",
            Modifiers {
                control: true,
                ..Default::default()
            },
            cx,
        );
    })
    .expect("second dirty tab");
    cx.run_until_parked();
    append_to_editor(handle, " kept", cx);
    fs::remove_file(&beta).expect("remove beta on disk");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.reload(window, cx));
    })
    .expect("reload notes");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let shell = shell.read(cx);
        assert_eq!(tab_paths(shell), ["alpha.md", "folder/beta.md"]);
        assert_eq!(active_path(shell).as_deref(), Some("folder/beta.md"));
        assert!(editor_value(shell, cx).ends_with(" kept"));
        assert!(!beta.exists(), "reload must not recreate a deleted note");

        window.press("ctrl-s", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_some());
    })
    .expect("deleted tab keeps its buffer and conflicts on save");
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), alpha_on_disk);
}

#[gpui_kit::test]
fn note_shortcuts_ignore_a_hidden_note_while_the_event_form_is_open(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        window.press("ctrl-s", cx);
        window.press("f5", cx);
        window.render_frame(cx);
    })
    .expect("note shortcuts in the event form");

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("alpha note"),
        "# Alpha\n\n- one\n- two",
        "ctrl-s must not save the note behind the event form"
    );
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.calendar_editor.is_some());
        let tab = shell.tabs.first().expect("note tab");
        assert!(!tab.preview, "f5 must not flip the hidden note to preview");
        assert!(tab.is_dirty(cx), "the hidden note keeps its unsaved buffer");
    });
}

// --- calendar hardening (M8-016) ---

#[test]
fn calendar_week_label_names_the_start_year_when_the_week_crosses_new_year() {
    let days = calendar_view::week_days(jiff::civil::date(2027, 1, 1));
    assert_eq!(days.first(), Some(&jiff::civil::date(2026, 12, 28)));
    let label = calendar_view::week_label(&days);
    assert!(label.contains("2026") && label.contains("2027"), "{label}");

    // A week inside one year keeps the short start form.
    let inside = calendar_view::week_days(jiff::civil::date(2026, 11, 25));
    assert_eq!(calendar_view::week_label(&inside), "Nov 23 – Nov 29, 2026");
}

#[gpui_kit::test]
fn a_calendar_draft_survives_a_sidebar_event_click(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.input("Draft", cx);
        // The sidebar stays visible beside the modal form; its rows must not
        // replace the draft behind the form's back.
        window.click("calendar-day-event-0", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("draft refusal")
            .to_owned();
        assert!(message.contains("Save or cancel"), "{message:?}");
    })
    .expect("sidebar click keeps the draft");
    let title = cx.update(|cx| {
        shell
            .read(cx)
            .calendar_editor
            .as_ref()
            .expect("editor")
            .title
            .clone()
    });
    assert_eq!(cx.update(|cx| title.read(cx).value().to_string()), "Draft");
}

#[gpui_kit::test]
fn leaving_the_calendar_with_a_draft_shows_the_refusal_in_the_form(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.input("Draft", cx);
        window.press("ctrl-shift-c", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_some());
        assert!(window.try_find("calendar-editor").is_some());
        // The header message would sit behind the modal overlay.
        assert!(window.try_find("calendar-message").is_none());
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("leave refusal")
            .to_owned();
        assert!(message.contains("Save or cancel"), "{message:?}");
    })
    .expect("toggle refuses");

    // Escape still closes only the form, then a second Escape leaves.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        assert!(window.try_find("calendar-editor").is_none());
        assert!(window.try_find("calendar").is_some());
        window.press("escape", cx);
        assert!(window.try_find("calendar").is_none());
    })
    .expect("escape closes the form first");
}

#[gpui_kit::test]
fn calendar_navigation_and_form_actions_are_buttons(cx: &mut TestAppContext) {
    let (temp, today, _) = calendar_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("calendar-prev").role(), Some(Role::Button));
        assert_eq!(window.find("calendar-next").role(), Some(Role::Button));

        window.press("n", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-editor-save").role(),
            Some(Role::Button)
        );
        assert_eq!(
            window.find("calendar-editor-cancel").role(),
            Some(Role::Button)
        );
        assert!(window.try_find("calendar-editor-delete").is_none());
        window.press("escape", cx);

        window.click(format!("calendar-event-{today}-0"), cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-editor-delete").role(),
            Some(Role::Button)
        );
    })
    .expect("roles");
}

#[gpui_kit::test]
fn a_bad_ics_import_path_does_not_create_the_calendar_folder(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("i", cx);
    })
    .expect("import prompt");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input(temp.path().join("missing.ics").to_str().expect("path"), cx);
        window.press("enter", cx);
    })
    .expect("import bad path");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window
            .find("ics-message")
            .label()
            .expect("import error")
            .to_owned();
        assert!(message.contains("No .ics file"), "{message:?}");
    })
    .expect("import error shown");
    assert!(!temp.path().join("calendar").exists());
}

// --- projects hardening (M8-016) ---

/// One project task per folder, so a wrong task index opens the wrong file.
fn split_project_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Projects/Sic/_project.md"), "# Sic\n");
    write(&temp.path().join("Projects/Zed/_project.md"), "# Zed\n");
    write(
        &temp.path().join("Projects/Sic/sic.md"),
        "- [ ] model task\n",
    );
    write(&temp.path().join("Projects/Zed/zed.md"), "- [ ] zed task\n");
    temp
}

#[gpui_kit::test]
fn project_enter_ignores_a_stale_task_index(cx: &mut TestAppContext) {
    let temp = split_project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open dashboard");
    cx.run_until_parked();

    // A task reload can leave the saved index on the other project's row.
    cx.update(|cx| {
        shell.update(cx, |shell, _| shell.task_selected = 1);
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open project task");
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("Projects/Sic/sic.md".to_owned())
    );
}

#[gpui_kit::test]
fn reloading_projects_keeps_the_open_dashboard(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open dashboard");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.load_projects(window, cx));
        window.render_frame(cx);
        assert!(
            window.try_find("project-missing").is_none(),
            "dashboard blanked while the project list reloaded"
        );
        assert_eq!(window.find("project-title").label(), Some("Sic"));
    })
    .expect("reload projects");

    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("project-title").label(), Some("Sic"));
    })
    .expect("reloaded dashboard");
}

#[gpui_kit::test]
fn reloading_tasks_keeps_the_dashboard_rows(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open dashboard");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.load_tasks(window, cx));
        window.render_frame(cx);
        assert!(
            window.try_find("project-tasks-loading").is_none(),
            "dashboard dropped its rows for the loading state"
        );
        assert!(window.try_find("task-0").is_some());
    })
    .expect("reload tasks");

    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("task-0").is_some());
    })
    .expect("reloaded dashboard");
}

// --- palette and content hardening (M8-016) ---

#[gpui_kit::test]
fn command_palette_new_folder_and_new_project_open_their_prompts(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    for (query, mode) in [
        ("new folder", PaletteMode::NewFolder),
        ("new project", PaletteMode::NewProject),
    ] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            shell.update(cx, |shell, cx| {
                if let Some(palette) = &shell.palette {
                    palette
                        .state
                        .update(cx, |state, cx| state.set_query(query, window, cx));
                }
            });
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("run create command");
        cx.run_until_parked();

        assert_eq!(
            cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode)),
            Some(mode),
            "{query} must open its prompt instead of staying in the command list"
        );
        cx.update_window(handle, |_, window, cx| window.press("escape", cx))
            .expect("close prompt");
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn a_new_search_query_drops_the_older_hits_before_enter(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("first query");
    settle_search(cx);
    let before = cx.update(|cx| active_path(shell.read(cx)));
    assert_eq!(
        cx.update(|cx| shell
            .read(cx)
            .palette
            .as_ref()
            .map(|palette| palette.hits.len())),
        Some(1),
        "the first query finds a hit"
    );

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("another", window, cx));
            }
        });
    })
    .expect("second query");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            command_rows(window).is_empty(),
            "old hits must not stay confirmable under the new query"
        );
        assert_eq!(window.find("search-empty").label(), Some("Searching…"));
        window.press("enter", cx);
    })
    .expect("confirm before the new results arrive");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        before,
        "enter on the empty waiting list must not open the old hit"
    );
    assert!(
        cx.update(|cx| shell.read(cx).palette.is_some()),
        "enter on the empty waiting list keeps the palette"
    );

    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Beta"]);
        let snippet = shell
            .read(cx)
            .palette
            .as_ref()
            .and_then(|palette| palette.hits.first().map(|hit| hit.snippet.clone()))
            .expect("hit snippet");
        assert!(
            !snippet.contains('\n'),
            "snippets are joined once: {snippet:?}"
        );
    })
    .expect("new results");
}

#[gpui_kit::test]
fn a_search_result_from_a_closed_palette_does_not_populate_the_next_one(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.run_search("needle", window, cx));
        shell.update(cx, |shell, cx| shell.close_palette(window, cx));
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Search, window, cx)
        });
    })
    .expect("reopen search before the query settles");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            command_rows(window).is_empty(),
            "the previous palette's hits must be discarded"
        );
        assert_eq!(
            window.find("search-empty").label(),
            Some("Type to search notes")
        );
    })
    .expect("fresh palette");
}

#[gpui_kit::test]
fn search_without_an_index_reports_the_error_instead_of_indexing_forever(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("search-empty").label(),
            Some("Search is unavailable: no index path."),
            "a missing index path is an error, not an endless indexing notice"
        );
    })
    .expect("error message");
}

#[gpui_kit::test]
fn a_failed_note_open_from_the_palette_keeps_focus_on_the_shell(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "the editor starts focused"
        );
        fs::remove_file(temp.path().join("zeta.md")).expect("remove the note after scanning");
        window.press("ctrl-p", cx);
    })
    .expect("open the palette from the editor");

    cx.update_window(handle, |_, window, cx| window.input("zeta", cx))
        .expect("type the missing note");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| shell
            .read(cx)
            .palette
            .as_ref()
            .map(|palette| palette.ranked.clone())),
        Some(vec!["zeta.md".to_owned()]),
        "the query ranks the missing note first"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open a note that is gone");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("note-error").is_some(),
            "the failed read is shown in the content pane"
        );
        assert!(
            shell.read(cx).focus.is_focused(window),
            "keys must not keep going to the hidden buffer the failed note replaced"
        );
    })
    .expect("error state");
}

// --- chrome hardening (M8-016) ---

#[gpui_kit::test]
fn view_menu_checks_the_showing_pane_while_the_calendar_tab_stays_open(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    open_task_pane(handle, cx);
    assert!(
        cx.update(|cx| shell.read(cx).calendar.is_some()),
        "the calendar tab stays open"
    );
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(window.find("menu-view-tasks").selected(), Some(true));
        assert_eq!(window.find("menu-view-calendar").selected(), Some(false));

        window.click("menu-view-notes", cx);
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(window.find("menu-view-notes").selected(), Some(true));
    })
    .expect("view menu checks");
}

#[gpui_kit::test]
fn pending_caret_matches_the_edited_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("focus the editor");
    set_caret(&shell, 0, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input("ZZ ", cx);
    })
    .expect("edit before the saved match");

    let text = cx.update(|cx| editor_value(shell.read(cx), cx));
    let expected = text.find("Alpha").expect("match in the edited buffer");
    assert_eq!(expected, 5, "the unsaved prefix moved the match");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.pending_caret = Some(("alpha.md".to_owned(), "Alpha".to_owned()));
            assert!(shell.apply_pending_caret(window, cx));
        });
    })
    .expect("apply the pending caret");

    let selected = cx.update(|cx| active_editor(shell.read(cx)).read(cx).cursor());
    assert_eq!(selected, expected);
}

#[gpui_kit::test]
fn closing_the_view_tab_index_closes_the_dashboard(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("tab-close:view").is_some());
        let view_index = shell.read(cx).tabs.len();
        shell.update(cx, |shell, cx| shell.close_tab(view_index, window, cx));
        window.render_frame(cx);
        assert!(shell.read(cx).calendar.is_none());
        assert!(!shell.read(cx).showing_view);
        assert!(window.try_find("tab-close:view").is_none());
        assert!(window.try_find("note-editor").is_some());
    })
    .expect("close the view tab");
}

#[gpui_kit::test]
fn a_same_length_edit_still_marks_the_tab_and_status_unsaved(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("focus the editor");
    set_caret(&shell, 0, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Delete then type: the buffer keeps the saved length but not its text.
        window.press("delete", cx);
        window.input("X", cx);
    })
    .expect("replace one character");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let value = editor_value(shell.read(cx), cx);
        assert!(tab_dirty(window, shell.read(cx), cx), "value was {value:?}");
        let status = window
            .find("status-vault")
            .label()
            .expect("status label")
            .to_owned();
        assert!(status.contains("unsaved"), "status was {status:?}");
    })
    .expect("same-length edit");
}

#[gpui_kit::test]
fn an_external_write_refuses_an_over_limit_preview_and_clears_conflict(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let text = "line\n".repeat(PREVIEW_MAX_LINES + 1);
    let hash = blake3::hash(text.as_bytes());

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            {
                let tab = shell.active_tab_mut().expect("active tab");
                tab.preview = true;
                tab.conflict = true;
            }
            shell.apply_tab_text(
                "alpha.md",
                NoteContent {
                    text: text.clone(),
                    hash,
                },
                window,
                cx,
            );
            let tab = shell.active_tab().expect("active tab");
            assert!(!tab.preview, "the over-limit preview returns to raw");
            assert!(!tab.conflict, "the applied bytes resolve the conflict");
        });
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        let message = window
            .find("note-message")
            .label()
            .expect("limit message")
            .to_owned();
        assert!(message.contains("Preview is limited"), "{message:?}");
    })
    .expect("external write");
}

// --- nav hardening (M8-016) ---

#[gpui_kit::test]
fn a_note_menu_opens_the_note_it_was_opened_on(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Right-click the alpha row.
        window.right_click("note-0", cx);
    })
    .expect("open the note menu");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_some());
        // Refresh the listing under the open menu: its old index no longer
        // names alpha.
        shell.update(cx, |shell, _| {
            if let Some(vault) = &mut shell.vault {
                vault.notes.retain(|note| note != "alpha.md");
            }
        });
        window.within("popup-menu").click(0usize, cx);
    })
    .expect("run Open from a stale note menu");
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned()),
        "the menu must not open the note now holding alpha's old index"
    );
}

#[gpui_kit::test]
fn a_tree_refresh_keeps_the_cursor_on_its_note(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // No tabs: the tree cursor, not the open note, owns the highlight.
        shell.update(cx, |shell, cx| shell.close_tab(0, window, cx));
        window.press("down", cx);
        let selected = shell
            .read(cx)
            .vault
            .as_ref()
            .and_then(|vault| vault.selected_path().map(str::to_owned));
        assert_eq!(selected.as_deref(), Some("zeta.md"));
        fs::remove_file(temp.path().join("alpha.md")).expect("remove note");
        shell.update(cx, |shell, _| shell.reload_tree());
    })
    .expect("refresh with a cursor");
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| {
            shell
                .read(cx)
                .vault
                .as_ref()
                .and_then(|vault| vault.selected_path().map(str::to_owned))
        }),
        Some("zeta.md".to_owned()),
        "the cursor follows its note when a removal shifts the indexes"
    );
}

#[gpui_kit::test]
fn creating_a_note_in_a_folded_folder_unfolds_it(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.toggle_folder("folder", cx);
            shell.create_note("gamma", Some("folder"), window, cx);
        });
        window.render_frame(cx);
        assert_eq!(window.find("note-2").label(), Some("folder/gamma.md"));
    })
    .expect("create a note in a folded folder");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn opening_a_folder_drops_its_rows_in_on_the_one_figure(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // Twice: a later opening must animate as well, not only the first.
    for _ in 0..2 {
        let dropping = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                shell.update(cx, |shell, cx| {
                    shell.toggle_folder("folder", cx);
                    assert!(shell.tree_reveal.is_none(), "folding is instant");
                    shell.toggle_folder("folder", cx);
                    assert_eq!(
                        shell
                            .tree_reveal
                            .as_ref()
                            .map(|(folder, _)| folder.as_str()),
                        Some("folder")
                    );
                });
                window.render_frame(cx);
                window.find("note-body-1").bounds().origin.y
            })
            .expect("open a folded folder");

        cx.executor().advance_clock(motion::ENTER / 2);
        cx.run_until_parked();
        let mid = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                window.find("note-body-1").bounds().origin.y
            })
            .expect("mid-reveal frame");

        cx.executor().advance_clock(motion::ENTER);
        cx.run_until_parked();

        let settled = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                assert!(shell.read(cx).tree_reveal.is_none());
                window.find("note-body-1").bounds().origin.y
            })
            .expect("settle the reveal");

        assert!(
            dropping < mid && mid < settled,
            "the rows drop into place over time: {dropping:?}, {mid:?}, {settled:?}"
        );
    }
}

#[gpui_kit::test]
fn trashing_a_folder_forgets_its_folded_state(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.toggle_folder("folder", cx);
            assert!(shell.collapsed.contains("folder"));
            shell.trash_entry("folder", window, cx);
        });
    })
    .expect("trash a folded folder");
    cx.run_until_parked();

    assert!(!temp.path().join("folder").exists());
    assert!(
        !cx.update(|cx| shell.read(cx).collapsed.contains("folder")),
        "fold state for the removed folder must not apply to a later folder"
    );
}

#[gpui_kit::test]
fn a_saved_workspace_restores_tabs_and_folded_folders(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    write(
        &temp.path().join(".ksic/workspace.json"),
        r#"{"tabs":["folder/beta.md","alpha.md","gone.md"],"active":"alpha.md","collapsed":["folder"]}"#,
    );
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let (paths, active, collapsed) = cx.update(|cx| {
        let shell = shell.read(cx);
        (
            shell
                .tabs
                .iter()
                .map(|tab| tab.path.clone())
                .collect::<Vec<_>>(),
            shell
                .active
                .and_then(|index| shell.tabs.get(index))
                .map(|tab| tab.path.clone()),
            shell.collapsed.clone(),
        )
    });
    assert_eq!(
        paths,
        vec!["folder/beta.md".to_owned(), "alpha.md".to_owned()],
        "missing notes are skipped and the saved order kept"
    );
    assert_eq!(active.as_deref(), Some("alpha.md"));
    assert_eq!(collapsed, BTreeSet::from(["folder".to_owned()]));
}

#[gpui_kit::test]
fn tab_changes_are_saved_to_the_workspace(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
            shell.activate_tab(0, window, cx);
            shell.toggle_folder("folder", cx);
        });
    })
    .expect("change the workspace");
    cx.run_until_parked();

    let workspace = Workspace::load(temp.path());
    assert_eq!(
        workspace.tabs,
        vec!["alpha.md".to_owned(), "zeta.md".to_owned()]
    );
    assert_eq!(workspace.active.as_deref(), Some("alpha.md"));
    assert_eq!(workspace.collapsed, BTreeSet::from(["folder".to_owned()]));
}

#[gpui_kit::test]
fn a_backlink_opens_when_the_vault_listing_missed_it(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("open beta");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-links", cx);
    })
    .expect("open links pane");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("backlink-0").label(), Some("alpha.md"));
        // The index can name a note the vault listing does not carry yet.
        shell.update(cx, |shell, _| {
            if let Some(vault) = &mut shell.vault {
                vault.notes.retain(|note| note != "alpha.md");
            }
        });
        window.press("enter", cx);
    })
    .expect("open a backlink missing from the listing");
    cx.run_until_parked();

    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");
}

// --- editor focus hardening follow-up (M8-016) ---

#[gpui_kit::test]
fn a_link_open_of_an_unreadable_note_keeps_focus_off_the_hidden_editor(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("alpha.md"),
        "# Alpha\n\n[[broken]]\n\n[[beta]]\n",
    );
    fs::write(temp.path().join("broken.md"), [0xff, 0xfe, 0x00]).expect("unreadable note");
    write(&temp.path().join("folder/beta.md"), "Beta body\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let alpha = cx.update(|cx| active_editor(shell.read(cx)));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(alpha.read(cx).focus_handle(cx).is_focused(window));
    })
    .expect("focus the first note");

    // Caret inside `[[broken]]`; ctrl-shift-enter opens it in a new tab.
    set_caret(&shell, 12, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-enter", cx);
    })
    .expect("open the unreadable link in a new tab");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(matches!(
            &active_note(shell.read(cx)).body,
            NoteBody::Error(_)
        ));
        assert!(
            !alpha.read(cx).focus_handle(cx).is_focused(window),
            "focus must leave the hidden buffer the failed note replaced"
        );
        assert!(
            shell.read(cx).focus.is_focused(window),
            "the shell keeps focus while the note is unreadable"
        );
    })
    .expect("error state");

    // Back to alpha; a link that loads still takes focus.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
        window.render_frame(cx);
    })
    .expect("return to alpha");
    set_caret(&shell, 24, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-enter", cx);
    })
    .expect("open the readable link in a new tab");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "a successful load focuses its editor"
        );
    })
    .expect("readable note focused");
}

// --- shell hardening (M8-016) ---

#[gpui_kit::test]
fn task_pane_keeps_the_keyboard_selection_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let mut body = String::new();
    for task in 0..400 {
        body.push_str(&format!("- [ ] task {task}\n"));
    }
    write(&temp.path().join("tasks.md"), &body);
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("end", cx);
        // The virtual list applies its deferred scroll on the next prepaint.
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("task-399").is_some(),
            "End must bring the last task into view"
        );
    })
    .expect("task pane end");
}

#[gpui_kit::test]
fn by_due_keeps_the_keyboard_selection_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let today = jiff::ZonedDateTime::now().date();
    let mut body = String::new();
    for task in 0..400 {
        let due = today
            .checked_add(jiff::Span::new().days(task + 1))
            .expect("due date");
        body.push_str(&format!("- [ ] due {task} 📅 {due}\n"));
    }
    write(&temp.path().join("due.md"), &body);
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_due_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("end", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("task-399").is_some(),
            "End must bring the last due task into view"
        );
    })
    .expect("by due end");
}

#[gpui_kit::test]
fn ctrl_g_toggles_the_grouping_without_opening_the_calendar(cx: &mut TestAppContext) {
    let (temp, _, _, _) = due_fixture();
    let root = temp.path().to_path_buf();
    let (handle, shell) = open_shell(Some(root.clone()), cx);
    cx.run_until_parked();
    open_due_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Due);
        assert!(!shell.read(cx).is_dashboard_open());
        assert!(window.try_find("calendar-title").is_none());
        assert!(window.try_find("task-group-overdue").is_some());
        assert_eq!(Workspace::load(&root).task_grouping, TaskGrouping::Due);

        window.press("ctrl-g", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Project);
        assert!(shell.read(cx).calendar.is_none(), "ctrl-g must not open it");
        assert!(window.try_find("task-group-no-project").is_some());
        assert_eq!(Workspace::load(&root).task_grouping, TaskGrouping::Project);

        window.press("ctrl-g", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Due);
        // Switching grouping clamps a selection By due hides.
        shell.update(cx, |shell, cx| {
            shell.task_selected = 5;
            shell.set_task_grouping(TaskGrouping::Project, cx);
            shell.set_task_grouping(TaskGrouping::Due, cx);
        });
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_selected, 4);
        assert_eq!(window.find("task-4").selected(), Some(true));
    })
    .expect("grouping toggle");
}

#[gpui_kit::test]
fn quick_capture_stays_closed_while_an_event_draft_is_open(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.input("Draft", cx);
        window.press("ctrl-n", cx);
        window.render_frame(cx);
        assert!(
            shell.read(cx).palette.is_none(),
            "capture must not open over the event form"
        );
        assert!(window.try_find("calendar-editor").is_some());
    })
    .expect("capture blocked");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn switching_vault_drops_old_tasks(cx: &mut TestAppContext) {
    let first = fixture_vault();
    let second = tempfile::tempdir().expect("second vault");
    write(
        &second.path().join(".ksic/workspace.json"),
        r#"{"task_grouping":"project"}"#,
    );
    let config = tempfile::tempdir().expect("config dir");
    let data = tempfile::tempdir().expect("data dir");
    let state = tempfile::tempdir().expect("state dir");
    let paths = app_runtime::AppPaths::from_dirs(
        config.path().to_path_buf(),
        data.path().to_path_buf(),
        state.path().to_path_buf(),
    );
    let (handle, shell) = open_shell_with_paths(
        Some(first.path().to_path_buf()),
        ShellPaths {
            app: Some(paths),
            ..Default::default()
        },
        cx,
    );
    cx.run_until_parked();
    shell.update(cx, |shell, cx| {
        shell.tasks = TaskList::Loaded(Vec::new());
        shell.task_message = Some("old task error".to_owned());
        shell.project_message = Some("old project error".to_owned());
        shell.set_task_grouping(TaskGrouping::Due, cx);
        cx.notify();
    });
    assert_eq!(
        Workspace::load(first.path()).task_grouping,
        TaskGrouping::Due,
        "the first vault keeps its grouping"
    );
    let old_load = shell.read_with(cx, |shell, _| shell.task_load_id);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-settings", cx);
        window.render_frame(cx);
        window.click("menu-settings-vault", cx);
    })
    .expect("choose vault");
    cx.simulate_path_prompt_response({
        let chosen = second.path().to_path_buf();
        move |_| Some(vec![chosen])
    });
    cx.run_until_parked();

    let (tasks_loading, load_id, task_message, project_message) = cx.update(|cx| {
        let shell = shell.read(cx);
        (
            matches!(shell.tasks, TaskList::Loading),
            shell.task_load_id,
            shell.task_message.clone(),
            shell.project_message.clone(),
        )
    });
    assert!(tasks_loading, "old vault tasks must not survive the switch");
    assert!(load_id > old_load, "in-flight loads must be invalidated");
    assert_eq!(task_message, None);
    assert_eq!(project_message, None);
    assert_eq!(
        cx.update(|cx| shell.read(cx).task_grouping),
        TaskGrouping::Project,
        "the new vault's grouping replaces the old one"
    );
}

#[gpui_kit::test]
fn a_stale_backlink_context_menu_opens_the_note_it_shows(cx: &mut TestAppContext) {
    let temp = link_fixture();
    write(&temp.path().join("gamma.md"), "# Gamma\n");
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("open beta");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-links", cx);
    })
    .expect("open links pane");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("backlink-0").label(), Some("alpha.md"));
        window.right_click("backlink-0", cx);
    })
    .expect("open backlink menu");
    // Simulate a refresh renumbering the list while the menu is still open.
    cx.update(|cx| {
        shell.update(cx, |shell, _| {
            shell.backlinks =
                BacklinkLoad::Loaded(vec!["gamma.md".to_owned(), "alpha.md".to_owned()]);
        });
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(menu_rows(window), ["Open", "Open in new tab"]);
        let mut menu = window.within("backlink-0");
        let open = menu
            .find_all_by_role(Role::MenuItem)
            .into_iter()
            .find(|row| row.label() == Some("Open"))
            .and_then(|row| row.path().last().cloned())
            .expect("Open item");
        menu.click(open, cx);
    })
    .expect("open from stale menu");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");
}

#[gpui_kit::test]
fn use_as_project_marks_an_existing_folder_in_place(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("notes/alpha.md"), "# Alpha\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.use_folder_as_project("notes", window, cx);
        });
    })
    .expect("mark folder");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("notes/_project.md")).expect("marker"),
        "# notes\n"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("notes/alpha.md")).expect("note"),
        "# Alpha\n",
        "marking a folder moves no notes"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("project-title").label(), Some("notes"));
        assert!(
            window.try_find("project-path").is_none(),
            "a top-level path repeats the title"
        );
    })
    .expect("project page");
}

#[gpui_kit::test]
fn a_folder_holding_a_project_cannot_become_one(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Projects/alpha/_project.md"), "# Alpha\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    assert!(
        !cx.update(|cx| shell.read(cx).can_use_as_project("Projects")),
        "an inner project would be nested"
    );

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.use_folder_as_project("Projects", window, cx)
        });
    })
    .expect("refused mark");
    assert!(
        !temp.path().join("Projects/_project.md").exists(),
        "the refusal writes no marker"
    );
}

#[gpui_kit::test]
fn move_to_folder_keeps_the_name_and_remaps_tabs(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    fs::create_dir_all(temp.path().join("archive")).expect("archive");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("open the note");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.move_entry("alpha.md", "archive", window, cx);
        });
    })
    .expect("move");
    cx.run_until_parked();

    assert!(!temp.path().join("alpha.md").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("archive/alpha.md")).expect("moved note"),
        "# Alpha\n"
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("archive/alpha.md".to_owned()),
        "the open tab follows the move"
    );
    assert!(cx.update(|cx| {
        shell
            .read(cx)
            .vault
            .as_ref()
            .is_some_and(|view| view.notes.iter().any(|note| note == "archive/alpha.md"))
    }));
}

#[gpui_kit::test]
fn move_to_folder_refuses_self_and_collisions(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("A/one.md"), "# One\n");
    write(&temp.path().join("A/B/two.md"), "# Two\n");
    write(&temp.path().join("dest/alpha.md"), "# Existing\n");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.move_entry("A", "A/B", window, cx);
        });
    })
    .expect("self move");
    assert_eq!(
        cx.update(|cx| shell.read(cx).entry_message.clone()),
        Some("A folder cannot move into itself.".to_owned())
    );
    assert!(temp.path().join("A/one.md").is_file());

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.move_entry("alpha.md", "dest", window, cx);
        });
    })
    .expect("collision");
    let message = cx.update(|cx| shell.read(cx).entry_message.clone());
    assert!(
        message
            .as_deref()
            .is_some_and(|message| message.contains("already exists")),
        "{message:?}"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("note stays"),
        "# Alpha\n"
    );
}

#[gpui_kit::test]
fn moving_the_open_project_folder_follows_it(cx: &mut TestAppContext) {
    let temp = project_fixture();
    fs::create_dir_all(temp.path().join("Archive")).expect("archive");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open project");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.move_entry("Projects/Sic", "Archive", window, cx);
        });
    })
    .expect("move");
    cx.run_until_parked();

    assert!(temp.path().join("Archive/Sic/_project.md").is_file());
    assert_eq!(
        cx.update(|cx| shell.read(cx).project_open.clone()),
        Some("Archive/Sic/_project.md".to_owned())
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("project-title").label(), Some("Sic"));
        assert_eq!(window.find("project-path").label(), Some("Archive/Sic"));
    })
    .expect("project followed the move");
}

#[gpui_kit::test]
fn a_root_project_captures_into_the_vault_inbox(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("_project.md"), "# Root\n");
    write(&temp.path().join("note.md"), "# Note\n");
    fs::create_dir_all(temp.path().join("notes")).expect("notes folder");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    assert!(
        !cx.update(|cx| shell.read(cx).can_use_as_project("notes")),
        "a root project owns every folder"
    );
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.click("project-new-task", cx);
        window.render_frame(cx);
        window.input("header task", cx);
        window.press("enter", cx);
    })
    .expect("capture from the page");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Inbox.md")).expect("inbox"),
        "- [ ] header task\n"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("capture", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("switch to capture");
    cx.run_until_parked();

    let (mode, target) = cx.update(|cx| {
        let shell = shell.read(cx);
        (
            shell.palette.as_ref().map(|palette| palette.mode),
            shell
                .palette
                .as_ref()
                .and_then(|palette| palette.target.clone()),
        )
    });
    assert_eq!(mode, Some(PaletteMode::Capture));
    assert_eq!(target.as_deref(), Some("Inbox.md"));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input("palette task", cx);
        window.press("enter", cx);
    })
    .expect("capture from the palette");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Inbox.md")).expect("inbox"),
        "- [ ] header task\n- [ ] palette task\n"
    );
}

#[gpui_kit::test]
fn trashing_the_open_project_refreshes_the_list(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open project");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.trash_entry("Projects/Sic", window, cx);
        });
    })
    .expect("trash the open project");
    cx.run_until_parked();

    assert_eq!(cx.update(|cx| shell.read(cx).project_count()), 0);
    assert_eq!(cx.update(|cx| shell.read(cx).project_open.clone()), None);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("project-message").label(),
            Some("Project not found")
        );
        assert!(window.try_find("project-0").is_none());
    })
    .expect("the deleted project is gone");
}

#[gpui_kit::test]
fn palette_use_folder_as_project_opens_the_path_prompt(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("notes/alpha.md"), "# Alpha\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("use folder", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("open the use-as-project prompt");

    let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
    assert_eq!(mode, Some(PaletteMode::UseFolder));
}

#[gpui_kit::test]
fn project_repository_link_writes_and_removes_only_repo(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    init_repo(&temp.path().join("repo"));
    write(
        &temp.path().join("Projects/Sic/_project.md"),
        "---\ntitle: Sic\nnote: keep\n---\n# Sic\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open the project");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_project_repo(Some(temp.path().join("repo")), window, cx);
        });
    })
    .expect("link repository");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Projects/Sic/_project.md")).expect("marker"),
        "---\ntitle: Sic\nnote: keep\nrepo: \"repo\"\n---\n# Sic\n",
        "only repo is written and the vault path is relative"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("project-repo-path").label(), Some("repo"));
        assert!(window.try_find("project-repo-status").is_none());
    })
    .expect("path reloaded");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.remove_repository(window, cx);
        });
    })
    .expect("remove repository");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("Projects/Sic/_project.md")).expect("marker"),
        "---\ntitle: Sic\nnote: keep\n---\n# Sic\n"
    );
}

#[gpui_kit::test]
fn project_repository_change_refuses_a_dirty_marker(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let marker = temp.path().join("Projects/Sic/_project.md");
    let before = fs::read_to_string(&marker).expect("marker");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        shell.update(cx, |shell, cx| {
            shell.open_vault_note("Projects/Sic/_project.md", window, cx);
        });
    })
    .expect("open the marker note");
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_project_repo(Some(temp.path().join("repo")), window, cx);
        });
    })
    .expect("refuse the change");
    cx.run_until_parked();

    assert_eq!(fs::read_to_string(&marker).expect("marker"), before);
    assert_eq!(
        cx.update(|cx| shell.read(cx).repo_message.clone()),
        Some(UNSAVED_REPO.to_owned())
    );
}

#[gpui_kit::test]
fn project_repository_refuses_a_non_git_folder_without_writing(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    fs::create_dir_all(temp.path().join("plain")).expect("plain folder");
    let marker = temp.path().join("Projects/Sic/_project.md");
    write(&marker, "---\ntitle: Sic\n---\n# Sic\n");
    let before = fs::read_to_string(&marker).expect("marker");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open the project");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_project_repo(Some(temp.path().join("plain")), window, cx);
        });
    })
    .expect("refuse the folder");
    cx.run_until_parked();

    assert_eq!(fs::read_to_string(&marker).expect("marker"), before);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window.find("project-repo-message");
        let message = message.label().expect("message");
        assert!(message.contains("Not a git repository"), "{message:?}");
    })
    .expect("inline refusal");
}

#[gpui_kit::test]
fn tasks_pane_groups_by_project_and_skips_headers(cx: &mut TestAppContext) {
    let temp = split_project_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-group-Projects/Sic/_project.md").label(),
            Some("Sic - 1 open")
        );
        assert_eq!(
            window.find("task-group-Projects/Zed/_project.md").label(),
            Some("Zed - 1 open")
        );
        assert_eq!(window.find("task-0").label(), Some("[ ] model task - sic"));
        assert_eq!(window.find("task-1").label(), Some("[ ] zed task - zed"));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("2 open tasks"), "status was {status:?}");

        window.press("down", cx);
        assert_eq!(
            window.find("task-1").selected(),
            Some(true),
            "the Zed header is skipped"
        );
    })
    .expect("grouped tasks");
}

#[gpui_kit::test]
fn capture_target_follows_the_page_and_the_active_note(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| shell.read(cx).capture_target()),
        "Projects/Broken/Inbox.md",
        "the restored first note is inside the Broken project folder"
    );
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open the project");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| shell.read(cx).capture_target()),
        "Projects/Sic/Inbox.md"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        assert_eq!(
            shell
                .read(cx)
                .palette
                .as_ref()
                .and_then(|palette| palette.target.clone()),
            Some("Projects/Sic/Inbox.md".to_owned())
        );
        window.input("ship it", cx);
        window.press("enter", cx);
    })
    .expect("capture from the page");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("Projects/Sic/Inbox.md")).expect("inbox"),
        "- [ ] ship it\n"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        shell.update(cx, |shell, cx| {
            shell.open_vault_note("Projects/Sic/alpha.md", window, cx);
        });
    })
    .expect("open a project note");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| shell.read(cx).capture_target()),
        "Projects/Sic/Inbox.md",
        "the active note's folder wins when no page is open"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_vault_note("plain.md", window, cx);
        });
    })
    .expect("open a note outside every project");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| shell.read(cx).capture_target()),
        "Inbox.md",
        "a note outside a project captures into the vault Inbox"
    );
}

#[gpui_kit::test]
fn due_date_prompt_sets_and_clears_only_the_token(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let alpha = temp.path().join("alpha.md");
    let before = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::DueDate)
        );
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("2026-12-15", window, cx));
            }
        });
        window.press("enter", cx);
    })
    .expect("set the due date");
    cx.run_until_parked();

    let text = fs::read_to_string(&alpha).expect("alpha");
    assert!(
        text.contains("- [ ] alpha task 📅 2026-12-15 project: app\n"),
        "{text:?}"
    );
    assert!(text.contains("- [x] done task 📅 2026-11-19\n"), "{text:?}");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("shift-d", cx);
    })
    .expect("clear the due date");
    cx.run_until_parked();

    let cleared = fs::read_to_string(&alpha).expect("alpha");
    assert!(
        cleared.contains("- [ ] alpha task project: app\n"),
        "{cleared:?}"
    );
    assert!(!cleared.contains("2026-12-15"), "{cleared:?}");
    assert_eq!(
        before.matches("📅").count(),
        cleared.matches("📅").count() + 1,
        "only the selected token changed"
    );
}

#[gpui_kit::test]
fn due_date_prompt_rejects_an_invalid_date_and_stays_open(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("soon", window, cx));
            }
        });
        window.press("enter", cx);
    })
    .expect("invalid due date");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::DueDate)
        );
        assert_eq!(
            shell.read(cx).due_message.as_deref(),
            Some(DUE_FORMAT),
            "the parse error is stored"
        );
        let message = window.find("due-message");
        assert_eq!(message.label(), Some(DUE_FORMAT));
    })
    .expect("invalid due date");
}

#[gpui_kit::test]
fn due_commands_are_offered_only_with_a_task_in_reach(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    assert!(cx.update(|cx| shell.read(cx).task_commands().is_empty()));

    open_task_pane(handle, cx);
    let commands = cx.update(|cx| {
        shell
            .read(cx)
            .task_commands()
            .into_iter()
            .map(|(label, _)| label)
            .collect::<Vec<_>>()
    });
    assert_eq!(commands, ["Set due date", "Clear due date"]);
}

#[gpui_kit::test]
fn project_folders_name_the_remote_host_in_their_mark(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    for (name, url) in [
        ("Hub", "https://github.com/q/sic.git"),
        ("Lab", "git@gitlab.com:q/sic.git"),
        ("Forge", "https://codeberg.org/q/sic.git"),
    ] {
        let repo = temp.path().join(format!("repos/{name}"));
        init_repo(&repo);
        git(&repo, &["remote", "add", "origin", url]);
        write(
            &temp.path().join(format!("Projects/{name}/_project.md")),
            &format!("---\nrepo: repos/{name}\n---\n# {name}\n"),
        );
    }
    write(&temp.path().join("Projects/Plain/_project.md"), "# Plain\n");
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for (name, label) in [
            ("Hub", "Hub, project folder, GitHub repository"),
            ("Lab", "Lab, project folder, GitLab repository"),
            ("Forge", "Forge, project folder, repository"),
            ("Plain", "Plain, project folder, no repository"),
        ] {
            assert_eq!(
                window.find(format!("folder-Projects/{name}")).label(),
                Some(label),
                "{name}"
            );
        }
    })
    .expect("frame");
}

#[gpui_kit::test]
fn the_calendar_header_keeps_every_action_at_the_minimum_window(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    // The category filter is the widest action; the header must still fit it.
    let events = temp.path().join("calendar/one.ics");
    let text = std::fs::read_to_string(&events).expect("fixture calendar");
    write(
        &events,
        &text.replacen(
            "SUMMARY:Release day\r\n",
            "SUMMARY:Release day\r\nCATEGORIES:Design\r\n",
            1,
        ),
    );
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.resize(size(px(640.), px(480.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        assert_eq!(window.bounds().size, size(px(640.), px(480.)));
        let calendar = window.find("calendar").bounds();
        assert!(
            window.try_find("calendar-category-filter").is_some(),
            "the categories load"
        );
        for action in [
            "calendar-new",
            "calendar-month",
            "calendar-week",
            "calendar-close",
        ] {
            let bounds = window.find(action).bounds();
            assert!(
                bounds.left() >= calendar.left() && bounds.right() <= calendar.right(),
                "{action} stays inside the calendar pane: {bounds:?} in {calendar:?}"
            );
        }
    })
    .expect("minimum window");
}

#[gpui_kit::test]
fn the_project_header_keeps_every_action_at_the_minimum_window(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.resize(size(px(640.), px(480.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        let header = window.find("project-header").bounds();
        for action in [
            "project-back",
            "project-new-note",
            "project-new-task",
            "project-new-event",
            "project-close",
        ] {
            let bounds = window.find(action).bounds();
            assert!(
                bounds.left() >= header.left() && bounds.right() <= header.right(),
                "{action} stays inside the project header: {bounds:?} in {header:?}"
            );
        }
    })
    .expect("minimum window");
}

#[gpui_kit::test]
fn the_event_form_keeps_its_footer_in_view_at_the_minimum_window(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.resize(size(px(640.), px(480.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        window.click("calendar-new", cx);
        window.render_frame(cx);
        let window_bounds = window.bounds();
        let form = window.find("calendar-editor").bounds();
        let save = window.find("calendar-editor-save").bounds();
        assert!(
            form.bottom() <= window_bounds.bottom(),
            "the form stays inside the window: {form:?} in {window_bounds:?}"
        );
        assert!(
            save.bottom() <= window_bounds.bottom(),
            "Save stays in view: {save:?} in {window_bounds:?}"
        );
        // The title and fields share one scroll area; the footer is a sibling.
        let fields = window.find("calendar-editor-fields").bounds();
        assert!(
            window.find("calendar-editor-title").bounds().bottom() <= fields.bottom(),
            "the title is inside the scroll area"
        );
    })
    .expect("minimum window");
}

#[gpui_kit::test]
fn clicking_a_task_marker_toggles_without_opening_the_note(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("task-toggle-1", cx);
    })
    .expect("toggle marker");
    cx.run_until_parked();

    assert!(
        fs::read_to_string(temp.path().join("alpha.md"))
            .expect("alpha")
            .contains("- [x] later task"),
        "the marker toggled its own note"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let toggled = (0..6).any(|index| {
            window
                .try_find(format!("task-{index}"))
                .and_then(|row| row.label().map(str::to_owned))
                .is_some_and(|label| label == "[x] later task - high")
        });
        assert!(toggled, "the toggled row is listed");
        // The marker is a direct action, not a cursor move.
        assert_eq!(window.find("task-0").selected(), Some(true));
        assert_eq!(shell.read(cx).pane, SidebarPane::Tasks);
    })
    .expect("marker stays in the pane");
}

#[gpui_kit::test]
fn opening_a_task_row_keeps_it_selected(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("task-2", cx);
    })
    .expect("open beta");
    cx.run_until_parked();

    assert_eq!(cx.update(|cx| shell.read(cx).task_selected), 2);
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );

    open_task_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("task-2").selected(), Some(true));
    })
    .expect("selection follows the click");
}

#[gpui_kit::test]
fn reloading_tasks_keeps_the_pane_rows(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_task_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.load_tasks(window, cx));
        window.render_frame(cx);
        assert!(
            window.try_find("sidebar-empty").is_none(),
            "the pane dropped its rows for the loading state"
        );
        assert!(window.try_find("task-0").is_some());
    })
    .expect("reload tasks");

    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("task-0").is_some());
    })
    .expect("reloaded tasks");
}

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

#[gpui_kit::test]
fn the_tree_hides_calendar_and_ksic(cx: &mut TestAppContext) {
    let temp = plumbing_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let view = shell.read(cx).vault.as_ref().expect("vault");
        assert_eq!(view.notes, ["alpha.md", "folder/beta.md", "zeta.md"]);
        assert_eq!(view.folders, ["folder"]);
        assert!(window.try_find("note-3").is_none());
        assert!(window.try_find("folder-calendar").is_none());
        assert!(window.try_find("folder-.ksic").is_none());
        assert!(window.try_find("folder-folder").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.starts_with("3 notes"), "status was {status:?}");
    })
    .expect("render the tree");
    assert!(temp.path().join("calendar/event.ics").is_file());
}

#[gpui_kit::test]
fn the_quick_switcher_skips_calendar_and_ksic(cx: &mut TestAppContext) {
    let temp = plumbing_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Notes, window, cx)
        });
    })
    .expect("open the quick switcher");
    cx.update(|cx| shell.update(cx, |shell, cx| shell.rank_notes("stray", cx)));
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert!(
        ranked.iter().all(|path| !path.contains("stray")),
        "{ranked:?}"
    );
    cx.update(|cx| shell.update(cx, |shell, cx| shell.rank_notes("state", cx)));
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert!(
        ranked.iter().all(|path| !path.starts_with(".ksic")),
        "{ranked:?}"
    );
}

#[gpui_kit::test]
fn search_never_finds_calendar_or_ksic_notes(cx: &mut TestAppContext) {
    let temp = plumbing_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("plumbingneedle", cx))
        .expect("type query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(command_rows(window).is_empty());
        assert_eq!(
            window.find("search-empty").label(),
            Some("No results found.")
        );
    })
    .expect("no hits from plumbing");
}

#[test]
fn the_garden_has_no_plumbing_plants() {
    let temp = plumbing_fixture();
    let vault = Vault::open(temp.path()).expect("vault");
    let index = panes::pane_index(&vault, None).expect("index");
    let notes = index.note_summaries().expect("summaries");
    let edges = index.link_edges().expect("edges");
    let garden = garden::Garden::build(notes, edges);

    let mut paths: Vec<&str> = garden
        .plants
        .iter()
        .map(|plant| plant.path.as_str())
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, ["alpha.md", "folder/beta.md", "zeta.md"]);
}

#[test]
fn a_stale_index_row_for_plumbing_is_dropped_on_rescan() {
    // An index built before this filter holds `calendar/stray.md`; the next rescan
    // reconciles it away, so the Garden and search stop showing it.
    let temp = plumbing_fixture();
    let vault = Vault::open(temp.path()).expect("vault");
    let path = temp.path().join("index.sqlite3");
    let index = panes::pane_index(&vault, Some(&path)).expect("index");
    let paths = index.note_paths().expect("paths");
    assert!(
        paths.iter().all(|path| !path.starts_with("calendar/")),
        "{paths:?}"
    );
    assert!(
        paths.iter().all(|path| !path.starts_with(".ksic/")),
        "{paths:?}"
    );
}

#[test]
fn a_project_tab_is_named_by_its_folder_never_its_marker() {
    assert_eq!(
        project_tab_title("Compilers/_project.md", "vault"),
        "Compilers"
    );
    assert_eq!(project_tab_title("Uni/CS101/_project.md", "vault"), "CS101");
    assert_eq!(project_tab_title("_project.md", "vault"), "vault");
}

#[gpui_kit::test]
fn the_project_tab_never_reads_project(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // Before the project list loads, the title falls back to the folder name.
    cx.update(|cx| {
        shell.update(cx, |shell, _| {
            shell.project_open = Some("Projects/Sic/_project.md".to_owned());
        });
    });
    let label = cx.update(|cx| shell.read(cx).view_tab_label());
    assert_eq!(label.map(|(title, _)| title).as_deref(), Some("Sic"));

    // Once loaded, the same tab carries the project title.
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open the project page");
    cx.run_until_parked();
    let label = cx.update(|cx| shell.read(cx).view_tab_label());
    assert_eq!(label.map(|(title, _)| title).as_deref(), Some("Sic"));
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

#[test]
fn a_task_row_hides_its_source_only_for_the_inbox() {
    let inbox = task_record("Todo.md", "todo", "task", None, 0);
    let other = task_record("Inbox.md", "todo", "task", None, 0);
    let nested = task_record("Course/Todo.md", "todo", "task", None, 0);

    assert_eq!(sidebar_task_detail(&inbox, false, "Todo.md"), "");
    // The old default name is an ordinary note once the setting moves.
    assert_eq!(sidebar_task_detail(&other, false, "Todo.md"), "Inbox");
    assert_eq!(sidebar_task_detail(&nested, false, "Todo.md"), "Todo");
    assert_eq!(sidebar_task_detail(&other, false, "Inbox.md"), "");
}

#[gpui_kit::test]
fn the_inbox_setting_is_the_capture_note(cx: &mut TestAppContext) {
    let vault = tempfile::tempdir().expect("temp vault");
    let config = tempfile::tempdir().expect("temp config");
    write(
        &vault.path().join(".ksic/settings.json"),
        r#"{"inbox":"Todo.md"}"#,
    );
    write(&vault.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell_with_app_paths(vault.path(), config.path(), cx);
    cx.run_until_parked();

    assert_eq!(cx.update(|cx| shell.read(cx).capture_target()), "Todo.md");
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.capture_task("buy milk", None, window, cx)
        });
    })
    .expect("capture");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(vault.path().join("Todo.md")).expect("inbox"),
        "- [ ] buy milk\n"
    );
    assert!(!vault.path().join("Inbox.md").exists());
}

#[gpui_kit::test]
fn without_a_setting_the_inbox_is_inbox_md(cx: &mut TestAppContext) {
    let vault = tempfile::tempdir().expect("temp vault");
    let config = tempfile::tempdir().expect("temp config");
    write(&vault.path().join("note.md"), "# Note\n");
    let (_, shell) = open_shell_with_app_paths(vault.path(), config.path(), cx);
    cx.run_until_parked();

    assert_eq!(cx.update(|cx| shell.read(cx).capture_target()), "Inbox.md");
    assert!(cx.update(|cx| shell.read(cx).notes_notice.is_none()));
}

#[gpui_kit::test]
fn open_inbox_creates_and_opens_the_configured_note(cx: &mut TestAppContext) {
    let vault = tempfile::tempdir().expect("temp vault");
    let config = tempfile::tempdir().expect("temp config");
    write(
        &vault.path().join(".ksic/settings.json"),
        r#"{"inbox":"Notes/Todo.md"}"#,
    );
    write(&vault.path().join("Notes/other.md"), "# Other\n");
    let (handle, shell) = open_shell_with_app_paths(vault.path(), config.path(), cx);
    cx.run_until_parked();
    assert!(!vault.path().join("Notes/Todo.md").exists());

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.open_inbox(window, cx));
    })
    .expect("open inbox");
    cx.run_until_parked();

    assert!(vault.path().join("Notes/Todo.md").is_file());
    let active = cx.update(|cx| shell.read(cx).active_tab().map(|tab| tab.path.clone()));
    assert_eq!(active.as_deref(), Some("Notes/Todo.md"));

    // A second use opens the same note instead of failing or replacing it.
    write(&vault.path().join("Notes/Todo.md"), "- [ ] kept\n");
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.open_inbox(window, cx));
    })
    .expect("open inbox again");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(vault.path().join("Notes/Todo.md")).expect("inbox"),
        "- [ ] kept\n"
    );
}

#[gpui_kit::test]
fn open_inbox_is_a_palette_command(cx: &mut TestAppContext) {
    assert!(
        COMMANDS
            .iter()
            .any(|(label, id)| { *label == "Open inbox" && *id == CommandId::OpenInbox })
    );
    let vault = tempfile::tempdir().expect("temp vault");
    write(&vault.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(vault.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("open inbox", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("run Open inbox");
    cx.run_until_parked();

    assert!(vault.path().join("Inbox.md").is_file());
    let active = cx.update(|cx| shell.read(cx).active_tab().map(|tab| tab.path.clone()));
    assert_eq!(active.as_deref(), Some("Inbox.md"));
}

#[gpui_kit::test]
fn an_unreadable_vault_file_warns_and_is_left_alone(cx: &mut TestAppContext) {
    let vault = tempfile::tempdir().expect("temp vault");
    let config = tempfile::tempdir().expect("temp config");
    let broken = r#"{"inbox": "Todo.md", "#;
    write(&vault.path().join(".ksic/settings.json"), broken);
    write(&vault.path().join("note.md"), "# Note\n");
    let (_, shell) = open_shell_with_app_paths(vault.path(), config.path(), cx);
    cx.run_until_parked();

    let notice = cx
        .update(|cx| shell.read(cx).notes_notice.clone())
        .expect("a visible warning");
    assert_eq!(notice.tone, NoticeTone::Danger);
    assert!(
        notice.message.contains("settings.json"),
        "{}",
        notice.message
    );
    assert_eq!(cx.update(|cx| shell.read(cx).capture_target()), "Inbox.md");
    assert_eq!(
        fs::read_to_string(vault.path().join(".ksic/settings.json")).expect("settings"),
        broken
    );
}
