use super::*;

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
        assert!(!shell.read(cx).view_active());
        assert!(window.try_find("calendar-title").is_none());
        assert!(window.try_find("task-group-overdue").is_some());
        assert_eq!(Workspace::load(&root).task_grouping, TaskGrouping::Due);

        window.press("ctrl-g", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Project);
        assert!(
            shell.read(cx).calendar_tab().is_none(),
            "ctrl-g must not open it"
        );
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
