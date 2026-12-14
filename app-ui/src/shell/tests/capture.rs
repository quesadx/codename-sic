//! Capture routing, the natural-language prompt and its preview (M15-005).

use super::*;

fn today() -> jiff::civil::Date {
    jiff::ZonedDateTime::now().date()
}

fn capture(handle: AnyWindowHandle, text: &str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.input(text, cx);
        window.press("enter", cx);
    })
    .expect("capture");
    cx.run_until_parked();
}

fn open_note(shell: &Entity<Shell>, handle: AnyWindowHandle, path: &str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.open_vault_note(path, window, cx));
    })
    .expect("open note");
    cx.run_until_parked();
}

/// A course folder with two notes and a vault inbox that does not exist yet.
fn course_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("vault");
    write(&temp.path().join("Course/Week 3.md"), "# Week 3\n");
    write(&temp.path().join("Course/Week 4.md"), "# Week 4\n");
    temp
}

#[gpui_kit::test]
fn capture_in_a_note_appends_to_that_note(cx: &mut TestAppContext) {
    let temp = course_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "Course/Week 3.md", cx);
    assert_eq!(
        cx.update(|cx| shell.read(cx).capture_target()),
        "Course/Week 3.md"
    );

    capture(handle, "Read ch.4 fri !high", cx);

    let due = {
        let mut day = today();
        loop {
            day = day.tomorrow().expect("day");
            if day.weekday() == jiff::civil::Weekday::Friday {
                break day;
            }
        }
    };
    assert_eq!(
        fs::read_to_string(temp.path().join("Course/Week 3.md")).expect("note"),
        format!("# Week 3\n- [ ] Read ch.4 ⏫ 📅 {due}\n")
    );
    assert!(
        !temp.path().join("Inbox.md").exists(),
        "the vault inbox is untouched"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("Course/Week 4.md")).expect("sibling"),
        "# Week 4\n"
    );
    // The open tab shows the new line, clean.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            editor_value(shell.read(cx), cx),
            format!("# Week 3\n- [ ] Read ch.4 ⏫ 📅 {due}\n")
        );
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("tab updated");
}

#[gpui_kit::test]
fn no_per_folder_inbox_is_created(cx: &mut TestAppContext) {
    let temp = course_fixture();
    write_registry(temp.path(), r#"{ "projects": [ { "path": "Course" } ] }"#);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "Course/Week 4.md", cx);
    capture(handle, "one", cx);
    capture(handle, "two", cx);

    assert!(!temp.path().join("Course/Inbox.md").exists());
    assert_eq!(
        fs::read_to_string(temp.path().join("Course/Week 4.md")).expect("note"),
        "# Week 4\n- [ ] one\n- [ ] two\n"
    );
}

#[gpui_kit::test]
fn an_existing_folder_inbox_is_an_ordinary_note(cx: &mut TestAppContext) {
    let temp = course_fixture();
    write(&temp.path().join("Course/Inbox.md"), "- [ ] old task\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "Course/Week 3.md", cx);
    capture(handle, "new task", cx);

    assert_eq!(
        fs::read_to_string(temp.path().join("Course/Inbox.md")).expect("old inbox"),
        "- [ ] old task\n",
        "ksic stops writing it"
    );
    // Its task still counts.
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let labels: Vec<String> = (0..4)
            .filter_map(|index| {
                window
                    .try_find(format!("task-{index}"))
                    .and_then(|row| row.label().map(str::to_owned))
            })
            .collect();
        assert!(
            labels.iter().any(|label| label.contains("old task")),
            "{labels:?}"
        );
        assert!(shell.read(cx).tasks_selected());
    })
    .expect("old task listed");
}

#[gpui_kit::test]
fn capture_on_a_view_tab_goes_to_the_inbox(cx: &mut TestAppContext) {
    let temp = course_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "Course/Week 3.md", cx);
    open_tasks_tab(handle, cx);
    assert_eq!(cx.update(|cx| shell.read(cx).capture_target()), "Inbox.md");

    capture(handle, "Call mom", cx);

    assert_eq!(
        fs::read_to_string(temp.path().join("Inbox.md")).expect("inbox"),
        "- [ ] Call mom\n"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("Course/Week 3.md")).expect("note"),
        "# Week 3\n",
        "the note behind the view is not the target"
    );
}

#[gpui_kit::test]
fn the_hub_new_task_goes_through_the_same_route_into_the_projects_tasks_note(
    cx: &mut TestAppContext,
) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);
    cx.update_window(handle, |_, window, cx| {
        window.click("project-new-task", cx);
        assert_eq!(
            shell
                .read(cx)
                .palette
                .as_ref()
                .and_then(|palette| palette.target.clone()),
            Some("Projects/Sic/Tasks.md".to_owned())
        );
        window.input("ship it", cx);
        window.press("enter", cx);
    })
    .expect("new task from the hub");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Projects/Sic/Tasks.md")).expect("tasks note"),
        "- [ ] ship it\n"
    );
    assert!(!temp.path().join("Inbox.md").exists());
    assert!(!temp.path().join("Projects/Sic/Inbox.md").exists());
}

#[gpui_kit::test]
fn capture_inside_a_repo_goes_to_the_inbox_and_says_so(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    fs::create_dir_all(temp.path().join("code/.git")).expect("repo marker");
    write(&temp.path().join("code/docs/design.md"), "# Design\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "code/docs/design.md", cx);

    let route = cx.update(|cx| shell.read(cx).capture_route());
    assert_eq!(route.target, "Inbox.md");
    assert_eq!(
        route.hint.as_deref(),
        Some("design is in a repository, adding to Inbox instead")
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.render_frame(cx);
        let line = window.find("capture-preview");
        assert_eq!(
            line.label(),
            Some("design is in a repository, adding to Inbox instead")
        );
        window.input("Plan sprint", cx);
        window.press("enter", cx);
    })
    .expect("capture in a repo");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Inbox.md")).expect("inbox"),
        "- [ ] Plan sprint\n"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("code/docs/design.md")).expect("note"),
        "# Design\n",
        "nothing is written inside the repository"
    );
    assert!(!temp.path().join("code/Inbox.md").exists());
}

#[test]
fn a_repo_is_a_folder_with_git_below_the_vault_root() {
    let temp = tempfile::tempdir().expect("vault");
    fs::create_dir_all(temp.path().join(".git")).expect("root repo");
    fs::create_dir_all(temp.path().join("a/b/.git")).expect("nested repo");
    fs::create_dir_all(temp.path().join("a/c")).expect("plain folder");
    let root = temp.path();
    assert_eq!(
        tasks::repo_folder(root, "a/b/deep/note.md").as_deref(),
        Some("a/b")
    );
    assert_eq!(
        tasks::repo_folder(root, "a/b/note.md").as_deref(),
        Some("a/b")
    );
    assert_eq!(tasks::repo_folder(root, "a/c/note.md"), None);
    // The vault root itself is never "the repo": a vault under git still captures.
    assert_eq!(tasks::repo_folder(root, "note.md"), None);
    assert_eq!(tasks::repo_folder(root, "a/note.md"), None);
}

#[gpui_kit::test]
fn the_prompt_names_its_target_and_previews_the_parse(cx: &mut TestAppContext) {
    let temp = course_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "Course/Week 3.md", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.render_frame(cx);
        assert_eq!(
            shell
                .read(cx)
                .palette
                .as_ref()
                .and_then(|palette| palette.target.as_deref()),
            Some("Course/Week 3.md")
        );
        assert!(window.try_find("capture-preview").is_none());

        window.input("Call mom tomorrow !high", cx);
        window.render_frame(cx);
        let tomorrow = today().tomorrow().expect("tomorrow");
        let expected = format!(
            "Task - {} - high",
            date_picker::picker_date(tomorrow, today())
        );
        assert_eq!(
            window.find("capture-preview").label(),
            Some(expected.as_str())
        );
    })
    .expect("preview");
}

#[test]
fn the_preview_names_the_kind_date_and_priority() {
    let today = jiff::civil::Date::constant(2026, 12, 11);
    assert_eq!(capture_preview("", today), None);
    assert_eq!(capture_preview("   ", today), None);
    assert_eq!(capture_preview("Call mom", today).as_deref(), Some("Task"));
    assert_eq!(
        capture_preview("Call mom fri", today).as_deref(),
        Some("Task - Fri 18 Dec")
    );
    assert_eq!(
        capture_preview("Call mom fri !high", today).as_deref(),
        Some("Task - Fri 18 Dec - high")
    );
    assert_eq!(
        capture_preview("Call mom 2027-01-05", today).as_deref(),
        Some("Task - Tue 5 Jan 2027")
    );
    // An event does not store a priority, so its preview does not promise one.
    assert_eq!(
        capture_preview("Exam fri 14:00 !high", today).as_deref(),
        Some("Event - Fri 18 Dec 14:00–15:00")
    );
    // Escaped: the whole line is the title.
    assert_eq!(
        capture_preview("\\Call mom fri", today).as_deref(),
        Some("Task")
    );
}

#[test]
fn a_time_or_range_makes_the_preview_an_event() {
    let today = jiff::civil::Date::constant(2026, 12, 11);
    assert_eq!(
        capture_preview("Exam fri 14:00-16:00", today).as_deref(),
        Some("Event - Fri 18 Dec 14:00–16:00")
    );
    // A lone time is one hour, on today when no date is given.
    assert_eq!(
        capture_preview("Lab 2pm", today).as_deref(),
        Some("Event - Fri 11 Dec 14:00–15:00")
    );
    assert_eq!(
        capture_preview("Read ch.4 fri", today).as_deref(),
        Some("Task - Fri 18 Dec")
    );
}

#[test]
fn a_timetable_line_previews_its_weekdays_and_end() {
    let today = jiff::civil::Date::constant(2026, 12, 11);
    assert_eq!(
        capture_preview("Algorithms mon,wed 10:00-11:30 until 2027-05-30", today).as_deref(),
        Some("Event - Fri 11 Dec 10:00–11:30 - weekly Mon, Wed until Sun 30 May 2027")
    );
}

/// The one `.ics` the capture wrote under `calendar/`.
fn written_event(root: &Path) -> String {
    let mut files = fs::read_dir(root.join("calendar"))
        .expect("calendar dir")
        .map(|entry| entry.expect("entry").path());
    let path = files.next().expect("one event");
    assert!(files.next().is_none(), "exactly one event");
    fs::read_to_string(path).expect("ics")
}

#[gpui_kit::test]
fn a_range_in_a_course_note_makes_a_linked_event_not_a_task(cx: &mut TestAppContext) {
    let temp = course_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "Course/Week 3.md", cx);

    capture(handle, "Exam fri 14:00-16:00", cx);

    let ics = written_event(temp.path());
    assert!(ics.contains("SUMMARY:Exam"), "{ics}");
    assert!(ics.contains("X-SIC-LINK:Course/Week 3.md"), "{ics}");
    assert!(ics.contains("T140000"), "{ics}");
    assert!(ics.contains("DTEND:") && ics.contains("T160000"), "{ics}");
    assert_eq!(
        fs::read_to_string(temp.path().join("Course/Week 3.md")).expect("note"),
        "# Week 3\n",
        "no task is written"
    );
}

#[gpui_kit::test]
fn a_timetable_line_writes_one_weekly_event(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    capture(
        handle,
        "Algorithms mon,wed 10:00-11:30 until 2099-05-30",
        cx,
    );

    let ics = written_event(temp.path());
    assert!(ics.contains("SUMMARY:Algorithms"), "{ics}");
    for part in ["FREQ=WEEKLY", "BYDAY=MO,WE", "UNTIL=20990530T235959"] {
        assert!(ics.contains(part), "{part} in {ics}");
    }
    assert!(ics.contains("T100000") && ics.contains("T113000"), "{ics}");
}

#[gpui_kit::test]
fn a_date_only_line_stays_a_task_and_writes_no_event(cx: &mut TestAppContext) {
    let temp = course_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_note(&shell, handle, "Course/Week 3.md", cx);

    capture(handle, "Read ch.4 fri", cx);

    assert!(
        fs::read_to_string(temp.path().join("Course/Week 3.md"))
            .expect("note")
            .contains("- [ ] Read ch.4")
    );
    assert!(!temp.path().join("calendar").exists());
}

#[gpui_kit::test]
fn a_lone_time_elsewhere_is_a_one_hour_unlinked_event(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    capture(handle, "Lab 2pm", cx);

    let ics = written_event(temp.path());
    assert!(ics.contains("SUMMARY:Lab"), "{ics}");
    assert!(ics.contains("T140000") && ics.contains("T150000"), "{ics}");
    assert!(!ics.contains("X-SIC-LINK"), "{ics}");
}

#[gpui_kit::test]
fn a_backslash_writes_the_line_as_typed(cx: &mut TestAppContext) {
    let temp = course_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    capture(handle, "\\Fri night party fri", cx);

    // The restored first note is the one you are in.
    assert_eq!(
        fs::read_to_string(temp.path().join("Course/Week 3.md")).expect("note"),
        "# Week 3\n- [ ] Fri night party fri\n",
    );
}

#[gpui_kit::test]
fn typed_due_forms_show_as_due_dates_and_are_not_rewritten(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let source = "- [ ] plain due:2026-11-10\n- [ ] dataview [due:: 2026-11-12]\n";
    write(&temp.path().join("notes.md"), source);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let labels: Vec<String> = (0..3)
            .filter_map(|index| {
                window
                    .try_find(format!("task-{index}"))
                    .and_then(|row| row.label().map(str::to_owned))
            })
            .collect();
        assert!(
            labels
                .iter()
                .any(|label| label.starts_with("[ ] plain - ") && label.contains("10 Nov")),
            "{labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|label| label.starts_with("[ ] dataview - ") && label.contains("12 Nov")),
            "{labels:?}"
        );
        window.press("space", cx);
    })
    .expect("toggle one");
    cx.run_until_parked();

    // Toggling touches the checkbox byte and nothing else.
    let after = fs::read_to_string(temp.path().join("notes.md")).expect("notes");
    assert_eq!(after.matches("[x]").count(), 1, "{after:?}");
    assert_eq!(after.matches("due:2026-11-10").count(), 1, "{after:?}");
    assert_eq!(after.matches("[due:: 2026-11-12]").count(), 1, "{after:?}");
    assert_eq!(after.matches("📅").count(), 0, "{after:?}");
}

#[test]
fn the_prompt_names_a_note_by_its_file_name() {
    assert_eq!(note_name("Course/Week 3.md"), "Week 3");
    assert_eq!(note_name("Inbox.md"), "Inbox");
    assert_eq!(note_name("Notes/Todo"), "Todo");
}
