use super::*;

#[test]
fn filters_select_tasks_by_status_and_due_date() {
    let today = "2026-11-25";
    let tasks = [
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
    let listed = |filter| -> Vec<usize> {
        tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| task_matches(task, filter, today))
            .map(|(index, _)| index)
            .collect()
    };

    // Today is due today or late, as on Home; Overdue is only the late part.
    assert_eq!(listed(TaskFilter::Today), [0, 2]);
    assert_eq!(listed(TaskFilter::Upcoming), [3, 4]);
    assert_eq!(listed(TaskFilter::Overdue), [0]);
    assert_eq!(listed(TaskFilter::NoDate), [6]);
    // Done is every closed task, however dated.
    assert_eq!(listed(TaskFilter::Done), [1, 5]);
}

#[test]
fn a_task_row_names_its_project_note_and_date() {
    let mut task = task_record(
        "Course/Week 3.md",
        "todo",
        "Read ch.4",
        Some("2026-12-18"),
        0,
    );

    assert_eq!(
        task_context_text(&task, Some("Compilers"), "Inbox.md"),
        "Compilers - Week 3"
    );
    assert_eq!(task_context_text(&task, None, "Inbox.md"), "Week 3");
    assert_eq!(task_date_text(&task, "2026-12-11"), "18 Dec");

    task.due = None;
    task.scheduled = Some("2026-12-19".to_owned());
    task.priority = Some("high".to_owned());
    assert_eq!(task_date_text(&task, "2026-12-11"), "sched 19 Dec - high");
    // A date from an earlier year carries its year, so it cannot read as today.
    task.due = Some("2025-12-19".to_owned());
    task.scheduled = None;
    assert_eq!(task_date_text(&task, "2026-12-11"), "19 Dec 2025 - high");

    // The vault inbox is not worth naming, but its project still is.
    let inbox = task_record("Inbox.md", "todo", "Call mom", None, 0);
    assert_eq!(task_context_text(&inbox, None, "Inbox.md"), "");
    assert_eq!(task_context_text(&inbox, Some("Home"), "Inbox.md"), "Home");
    assert_eq!(task_date_text(&inbox, "2026-12-11"), "");
}

#[gpui_kit::test]
fn the_rail_toggle_collapses_and_the_notes_cell_reopens_the_sidebar(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let full = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let full = window.find("sidebar-panel").bounds().size.width;
            assert_eq!(window.find("tab-notes").selected(), Some(true));
            assert_eq!(window.find("rail-sidebar").label(), Some("Hide sidebar"));
            window.click("rail-sidebar", cx);
            window.render_frame(cx);
            assert!(!shell.read(cx).layout.sidebar);
            assert_eq!(window.find("rail-sidebar").label(), Some("Show sidebar"));
            assert_eq!(window.find("tab-notes").selected(), Some(false));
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
        // The Notes cell reveals the tree, so the rail is never a dead end.
        window.click("tab-notes", cx);
        window.render_frame(cx);
        assert!(window.try_find("sidebar").is_some());
    })
    .expect("settle the collapse and reopen");

    cx.executor().advance_clock(motion::ENTER * 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("sidebar-panel").bounds().size.width, full);
        assert_eq!(window.find("tab-notes").selected(), Some(true));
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
        assert_eq!(
            theme.mono_font_size,
            px(f32::from(app_runtime::Settings::EDITOR_FONT_SIZE_DEFAULT) * 1.5)
        );
    });
}

#[gpui_kit::test]
fn the_capture_action_opens_the_prompt(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_tab(handle, cx);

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
    .expect("capture from the Tasks tab");
}

#[gpui_kit::test]
fn each_filter_lists_its_tasks_and_enter_opens_the_note(cx: &mut TestAppContext) {
    let (temp, today, _tomorrow, later) = due_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_tab(handle, cx);

    let short = |date: &str| {
        let date = date.parse::<jiff::civil::Date>().expect("date");
        format!("{} {}", date.day(), date.strftime("%b"))
    };
    let today_date = today.parse::<jiff::civil::Date>().expect("today");
    let yesterday = today_date.yesterday().expect("yesterday").to_string();
    let tomorrow = today_date.tomorrow().expect("tomorrow").to_string();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        // Tasks is a tab: the strip holds it and the rail lights it.
        assert!(shell.read(cx).tasks_selected());
        assert_eq!(window.find("tab-tasks").selected(), Some(true));
        assert!(window.try_find("tab-close:view:tasks").is_some());
        // Today is the default filter.
        assert_eq!(window.find("task-filter-today").selected(), Some(true));
        assert_eq!(
            window.find("task-1").label(),
            Some(format!("[ ] today task - alpha - {}", short(&today)).as_str())
        );
        assert!(
            window.try_find("task-0").is_some(),
            "late work stays in Today"
        );
        assert!(window.try_find("task-2").is_none(), "tomorrow is not today");
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("5 open tasks"), "status was {status:?}");

        window.click("task-filter-overdue", cx);
        window.render_frame(cx);
        assert_eq!(window.find("task-filter-overdue").selected(), Some(true));
        assert_eq!(window.find("task-filter-today").selected(), Some(false));
        assert_eq!(
            window.find("task-0").label(),
            Some(format!("[ ] overdue task - alpha - {}", short(&yesterday)).as_str())
        );
        assert!(window.try_find("task-1").is_none());
        assert_eq!(window.find("task-0").selected(), Some(true));

        window.click("task-filter-upcoming", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("task-2").label(),
            Some(format!("[ ] tomorrow task - beta - {}", short(&tomorrow)).as_str())
        );
        assert_eq!(
            window.find("task-3").label(),
            Some(format!("[ ] later task - beta - {}", short(&later)).as_str())
        );
        assert!(
            window.try_find("task-4").is_none(),
            "no date is not upcoming"
        );

        window.click("task-filter-no-date", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("task-4").label(),
            Some("[ ] no due task - beta")
        );
        assert!(window.try_find("task-3").is_none());

        // Done lists every closed task: the cancelled one and the done one.
        window.click("task-filter-done", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("task-5").label(),
            Some(format!("[-] cancelled task - beta - {}", short(&today)).as_str())
        );
        assert_eq!(
            window.find("task-6").label(),
            Some(format!("[x] done task - alpha - {}", short(&yesterday)).as_str())
        );

        window.click("task-filter-upcoming", cx);
        window.render_frame(cx);
        // The selection moved off the rows each filter hid, onto the last one here.
        assert_eq!(window.find("task-3").selected(), Some(true));
        window.press("home", cx);
        assert_eq!(window.find("task-2").selected(), Some(true));
        window.press("down", cx);
        assert_eq!(window.find("task-3").selected(), Some(true));
        window.press("down", cx);
        assert_eq!(
            window.find("task-3").selected(),
            Some(true),
            "the end holds"
        );
        window.press("enter", cx);
    })
    .expect("filter navigation");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        // The note takes the surface; the Tasks tab stays in the strip.
        assert!(!shell.read(cx).tasks_selected());
        assert!(window.try_find("tab-close:view:tasks").is_some());
        assert_eq!(window.find("tab-tasks").selected(), Some(false));
    })
    .expect("opened due note");
}

#[gpui_kit::test]
fn a_toggled_task_leaves_its_filter_and_the_selection_stays_listed(cx: &mut TestAppContext) {
    let (temp, _, _, _) = due_fixture();
    let beta = temp.path().join("folder/beta.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Upcoming, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        assert_eq!(window.find("task-3").selected(), Some(true));
        window.press("space", cx);
    })
    .expect("toggle the later task");
    cx.run_until_parked();

    let text = fs::read_to_string(&beta).expect("toggled beta");
    assert!(text.contains("- [x] later task"), "{text:?}");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("task-3").is_none(),
            "a done task is not upcoming"
        );
        assert_eq!(window.find("task-2").selected(), Some(true));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("4 open tasks"), "status was {status:?}");
    })
    .expect("filter refreshed");
}

#[gpui_kit::test]
fn the_view_refreshes_after_capture(cx: &mut TestAppContext) {
    let (temp, _, _, _) = due_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.input("captured task", cx);
        window.press("enter", cx);
    })
    .expect("capture from the view");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let labels: Vec<String> = (0..8)
            .filter_map(|index| {
                window
                    .try_find(format!("task-{index}"))
                    .and_then(|row| row.label().map(str::to_owned))
            })
            .collect();
        // Captured into the vault inbox, whose name a row leaves out.
        assert!(
            labels.iter().any(|label| label == "[ ] captured task"),
            "captured task missing from {labels:?}"
        );
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 open tasks"), "status was {status:?}");
    })
    .expect("captured task listed");
}

#[gpui_kit::test]
fn the_view_refreshes_after_saving_the_open_note(cx: &mut TestAppContext) {
    let (temp, today, _, _) = due_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, &format!("- [ ] saved task 📅 {today}"), cx);
    open_tasks_flat(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("5 open tasks"), "status was {status:?}");

        window.press("ctrl-s", cx);
    })
    .expect("save from the view");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let date = today.parse::<jiff::civil::Date>().expect("today");
        let saved = format!(
            "[ ] saved task - alpha - {} {}",
            date.day(),
            date.strftime("%b")
        );
        let labels: Vec<String> = (0..8)
            .filter_map(|index| {
                window
                    .try_find(format!("task-{index}"))
                    .and_then(|row| row.label().map(str::to_owned))
            })
            .collect();
        assert!(
            labels.contains(&saved),
            "saved task missing from {labels:?}"
        );
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 open tasks"), "status was {status:?}");
    })
    .expect("saved task listed");
}

#[gpui_kit::test]
fn rows_show_title_note_and_date_together(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(
            window.find("task-0").label(),
            Some("[ ] alpha task - alpha - 20 Nov")
        );
        assert_eq!(window.find("task-0").selected(), Some(true));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("3 open tasks"), "status was {status:?}");

        window.click("task-filter-no-date", cx);
        window.render_frame(cx);
        // A priority mark rides with the date; a scheduled date plans the work, so it
        // leaves "No date".
        assert_eq!(
            window.find("task-1").label(),
            Some("[ ] later task - alpha - high")
        );
        assert!(window.try_find("task-2").is_none(), "scheduled is a date");

        window.click("task-filter-done", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("task-3").label(),
            Some("[x] done task - alpha - 19 Nov")
        );
        assert!(
            window.try_find("task-0").is_none(),
            "open tasks are not done"
        );
    })
    .expect("render tasks");
}

#[gpui_kit::test]
fn a_row_that_cannot_fit_both_keeps_its_title_and_drops_the_metadata(cx: &mut TestAppContext) {
    let today = jiff::ZonedDateTime::now().date();
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("a.md"),
        &format!("- [ ] Short title 📅 {today}\n"),
    );
    write(
        &temp.path().join("b.md"),
        &format!(
            "- [ ] Write the tokenizer for the compilers course and hand it in on time 📅 {today}\n"
        ),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_tab(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rem = window.rem_size();
        let one_line = rems(scale::ROW).to_pixels(rem);
        let two_lines = rems(scale::X10).to_pixels(rem);
        assert_eq!(window.find("task-0").bounds().size.height, one_line);
        assert_eq!(
            window.find("task-1").bounds().size.height,
            two_lines,
            "the metadata wraps below the title"
        );
        // The title is the row's label in full either way.
        let label = window.find("task-1").label().expect("label").to_owned();
        assert!(
            label.starts_with(
                "[ ] Write the tokenizer for the compilers course and hand it in on time"
            ),
            "{label:?}"
        );

        // A wider window gives the same row its one line back.
        shell.update(cx, |shell, cx| {
            shell.set_sidebar_width(SIDEBAR_MIN_WIDTH, cx);
        });
        window.render_frame(cx);
        assert_eq!(window.find("task-0").bounds().size.height, one_line);
    })
    .expect("narrow and wide rows");
}

#[gpui_kit::test]
fn task_keys_open_the_source_note(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("end", cx);
        assert_eq!(window.find("task-2").selected(), Some(true));
        window.press("home", cx);
        assert_eq!(window.find("task-0").selected(), Some(true));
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
        assert!(window.try_find("task-list").is_none());
    })
    .expect("open task note");
}

#[gpui_kit::test]
fn opening_a_task_puts_the_caret_on_its_line(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("task-2", cx);
    })
    .expect("open beta");
    cx.run_until_parked();

    let caret = shell.read_with(cx, |shell, cx| active_editor(shell).read(cx).cursor());
    // "beta task" starts after the checkbox of the note's only line.
    assert_eq!(caret, 6, "the caret lands on the task, not the note's top");
}

#[gpui_kit::test]
fn space_toggles_a_task_in_a_closed_note_and_back(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let beta = temp.path().join("folder/beta.md");
    let original = fs::read_to_string(&beta).expect("beta fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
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
        assert!(
            window.try_find("task-2").is_none(),
            "closed tasks are not overdue"
        );
    })
    .expect("beta left the filter");
    shell.update(cx, |shell, cx| shell.set_task_filter(TaskFilter::Done, cx));
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-3").label(),
            Some("[x] beta task - beta - sched 21 Nov")
        );
        window.press("end", cx);
        window.press("space", cx);
    })
    .expect("toggle beta back");
    cx.run_until_parked();

    assert_eq!(fs::read_to_string(&beta).expect("restored beta"), original);
    shell.update(cx, |shell, cx| {
        shell.set_task_filter(TaskFilter::Overdue, cx)
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-2").label(),
            Some("[ ] beta task - beta - sched 21 Nov")
        );
    })
    .expect("beta open again");
}

#[gpui_kit::test]
fn toggling_the_open_note_updates_the_editor_without_dirtying_it(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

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
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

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
            Some(unsaved_task_toggle("alpha.md").as_str())
        );
        assert_eq!(window.find("task-0").selected(), Some(true));
    })
    .expect("refusal shown");
}

#[gpui_kit::test]
fn a_stale_task_row_writes_nothing_and_refreshes(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);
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
    })
    .expect("stale row refused");
    shell.update(cx, |shell, cx| {
        // A scheduled date plans the work, so the task is due-like, not "No date".
        shell.set_task_filter(TaskFilter::Today, cx)
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The refresh dropped alpha's tasks; only beta's task remains.
        assert_eq!(
            window.find("task-0").label(),
            Some("[ ] beta task - beta - sched 21 Nov")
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
fn quick_capture_refreshes_the_view(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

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
fn quick_capture_saves_a_dirty_note_first(cx: &mut TestAppContext) {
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
    .expect("capture into the dirty note");
    cx.run_until_parked();

    // The unsaved edit went to disk first, then the task after it.
    let saved = fs::read_to_string(&inbox).expect("updated inbox");
    assert_eq!(saved, "# Inbox\n!\n- [ ] late\n");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("palette").is_none());
        assert_eq!(editor_value(shell.read(cx), cx), saved);
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean open inbox");
}

#[gpui_kit::test]
fn quick_capture_refuses_when_the_dirty_note_cannot_be_saved(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let inbox = temp.path().join("Inbox.md");
    write(&inbox, "# Inbox\n");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    // Another program changed the file under the unsaved buffer.
    write(&inbox, "# Inbox\nother\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-n", cx);
        window.input("late", cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("refused capture");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(&inbox).expect("inbox"),
        "# Inbox\nother\n",
        "nothing was written over the other program's change"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window.find("capture-message");
        let message = message.label().expect("the refusal");
        assert!(message.contains("changed on disk"), "{message:?}");
        assert!(window.try_find("palette").is_some(), "the prompt stays");
    })
    .expect("refusal stays in the prompt");
}

#[gpui_kit::test]
fn opening_a_task_with_an_unsaved_buffer_prompts(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("end", cx);
        window.press("enter", cx);
    })
    .expect("open task with dirty buffer");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("replace-prompt").is_some());
    })
    .expect("prompted task switch");
}

#[gpui_kit::test]
fn empty_vault_has_no_tasks(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("empty vault");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_tab(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tasks-empty").label(), Some("No tasks"));
        assert_eq!(window.find("task-group-project").selected(), Some(true));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("0 open tasks"), "status was {status:?}");
    })
    .expect("empty tasks");

    // ctrl-g inside Tasks flips the group-by; the empty list stays empty.
    open_tasks_flat(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-tasks").selected(), Some(true));
        assert_eq!(window.find("task-group-project").selected(), Some(false));
        assert_eq!(window.find("tasks-empty").label(), Some("No tasks"));
    })
    .expect("empty flat list");

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-projects").selected(), Some(true));
        assert_eq!(window.find("projects-empty").label(), Some("No projects"));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("0 projects"), "status was {status:?}");
    })
    .expect("empty projects");
}

#[gpui_kit::test]
fn an_empty_filter_says_so_and_the_done_filter_lists_closed_tasks(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "- [x] done task\n");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_tab(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("tasks-empty").label(),
            Some("Nothing due today")
        );
        assert!(window.try_find("task-0").is_none(), "closed task hidden");
        window.click("task-filter-done", cx);
        window.render_frame(cx);
        assert!(window.try_find("tasks-empty").is_none());
        assert_eq!(window.find("task-0").label(), Some("[x] done task - alpha"));
    })
    .expect("done filter");
}

#[gpui_kit::test]
fn task_index_error_is_shown_and_notes_stay_usable(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "plain\n");
    // An index path that is a directory cannot be opened and is not a corrupt file to
    // move aside, so the load fails. (An unreadable note is skipped, not fatal.)
    let index = tempfile::tempdir().expect("index dir");
    let (handle, shell) = open_shell_with_index(
        Some(temp.path().to_path_buf()),
        index.path().to_path_buf(),
        cx,
    );
    cx.run_until_parked();
    open_tasks_tab(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let error = window.find("task-error");
        let error = error.label().expect("task error");
        assert!(error.contains("unable to open"), "error was {error:?}");
    })
    .expect("task error");

    open_tasks_flat(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let error = window.find("task-error");
        let error = error.label().expect("task error");
        assert!(error.contains("unable to open"), "error was {error:?}");
        assert!(shell.read(cx).tasks_selected());
    })
    .expect("flat list error");
}

#[gpui_kit::test]
fn the_flat_list_renders_only_the_rows_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let mut body = String::new();
    for task in 0..400 {
        body.push_str(&format!("- [ ] task {task} 📅 2026-12-09\n"));
    }
    write(&temp.path().join("due.md"), &body);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_flat(handle, cx);
    shell.update(cx, |shell, cx| {
        shell.set_task_filter(TaskFilter::Overdue, cx)
    });
    cx.run_until_parked();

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
fn the_grouped_list_renders_only_the_rows_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let mut body = String::new();
    for task in 0..400 {
        body.push_str(&format!("- [ ] task {task}\n"));
    }
    write(&temp.path().join("tasks.md"), &body);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);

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
fn the_grouped_list_keeps_the_keyboard_selection_in_view(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let mut body = String::new();
    for task in 0..400 {
        body.push_str(&format!("- [ ] task {task}\n"));
    }
    write(&temp.path().join("tasks.md"), &body);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);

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
    .expect("grouped list end");
}

#[gpui_kit::test]
fn the_flat_list_keeps_the_keyboard_selection_in_view(cx: &mut TestAppContext) {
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
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_flat(handle, cx);
    shell.update(cx, |shell, cx| {
        shell.set_task_filter(TaskFilter::Upcoming, cx)
    });
    cx.run_until_parked();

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
fn ctrl_g_opens_a_flat_list_and_toggles_the_grouping(cx: &mut TestAppContext) {
    let (temp, _, _, _) = due_fixture();
    let root = temp.path().to_path_buf();
    let (handle, shell) = open_shell(Some(root.clone()), cx);
    cx.run_until_parked();
    open_tasks_flat(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // From a note, ctrl-g opens Tasks as one flat list and never the calendar.
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Flat);
        assert!(shell.read(cx).tasks_selected());
        assert!(shell.read(cx).calendar_tab().is_none());
        assert!(window.try_find("calendar-title").is_none());
        assert!(window.try_find("task-group-no-project").is_none());
        assert_eq!(window.find("task-group-project").selected(), Some(false));
        assert_eq!(Workspace::load(&root).task_grouping, TaskGrouping::Flat);

        // Inside Tasks it toggles the group-by.
        window.press("ctrl-g", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Project);
        assert!(
            shell.read(cx).calendar_tab().is_none(),
            "ctrl-g must not open it"
        );
        assert!(window.try_find("task-group-no-project").is_some());
        assert_eq!(window.find("task-group-project").selected(), Some(true));
        assert_eq!(Workspace::load(&root).task_grouping, TaskGrouping::Project);

        window.press("ctrl-g", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Flat);

        // The By project button is the same toggle.
        window.click("task-group-project", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Project);
        window.click("task-group-project", cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Flat);

        // Switching grouping clamps a selection the filter hides.
        shell.update(cx, |shell, cx| {
            shell.set_task_filter(TaskFilter::NoDate, cx);
            shell.task_selected = 5;
            shell.set_task_grouping(TaskGrouping::Project, cx);
            shell.set_task_grouping(TaskGrouping::Flat, cx);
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
        shell.tasks = TaskList::Loaded(vec![task_record("old.md", "todo", "old task", None, 0)]);
        shell.task_message = Some("old task error".to_owned());
        shell.project_message = Some("old project error".to_owned());
        shell.set_task_grouping(TaskGrouping::Flat, cx);
        cx.notify();
    });
    assert_eq!(
        Workspace::load(first.path()).task_grouping,
        TaskGrouping::Flat,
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
            // The switch lands on Home, which reloads: Loading, or the new vault's own.
            match &shell.tasks {
                TaskList::Loaded(tasks) => tasks.iter().all(|task| task.title != "old task"),
                _ => true,
            },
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
fn the_view_groups_by_project_and_skips_headers(cx: &mut TestAppContext) {
    let temp = split_project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-group-Projects/Sic").label(),
            Some("Sic - 1 task")
        );
        assert_eq!(
            window.find("task-group-Projects/Zed").label(),
            Some("Zed - 1 task")
        );
        // Each row still names its project and note.
        assert_eq!(
            window.find("task-0").label(),
            Some("[ ] model task - Sic - sic")
        );
        assert_eq!(
            window.find("task-1").label(),
            Some("[ ] zed task - Zed - zed")
        );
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
fn the_project_chip_narrows_the_list_to_one_project(cx: &mut TestAppContext) {
    let temp = split_project_fixture();
    write(&temp.path().join("loose.md"), "- [ ] loose task\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-project-chip").label(),
            Some("Filter by project, current All projects")
        );
        // Three undated tasks: Sic's, Zed's and the loose one.
        assert!(window.try_find("task-0").is_some());
        assert!(window.try_find("task-2").is_some());
        shell.update(cx, |shell, cx| {
            shell.set_task_project(Some("Projects/Zed".to_owned()), cx);
        });
        window.render_frame(cx);
        assert_eq!(
            window.find("task-project-chip").label(),
            Some("Filter by project, current Zed")
        );
        assert_eq!(
            window.find("task-1").label(),
            Some("[ ] zed task - Zed - zed")
        );
        assert!(window.try_find("task-0").is_none());
        assert!(window.try_find("task-2").is_none());
        // The chip is not saved: it is this sitting's focus.
        assert_eq!(Workspace::load(temp.path()).task_filter, TaskFilter::NoDate);

        shell.update(cx, |shell, cx| shell.set_task_project(None, cx));
        window.render_frame(cx);
        assert!(window.try_find("task-0").is_some());
        assert!(window.try_find("task-2").is_some());
    })
    .expect("project chip");
}

#[gpui_kit::test]
fn a_chip_on_a_vanished_project_lists_everything_again(cx: &mut TestAppContext) {
    let temp = split_project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);
    shell.update(cx, |shell, cx| {
        shell.set_task_project(Some("Projects/Gone".to_owned()), cx);
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            shell
                .read(cx)
                .tasks_view()
                .is_some_and(|view| view.project.is_none())
        );
        assert!(window.try_find("task-0").is_some());
        assert!(window.try_find("task-1").is_some());
    })
    .expect("chip cleared");
}

#[gpui_kit::test]
fn the_filter_and_grouping_survive_a_restart(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let root = temp.path().to_path_buf();
    let (handle, shell) = open_shell(Some(root.clone()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Done, cx);
    shell.update(cx, |shell, cx| {
        shell.set_task_grouping(TaskGrouping::Flat, cx)
    });
    let saved = Workspace::load(&root);
    assert_eq!(saved.task_filter, TaskFilter::Done);
    assert_eq!(saved.task_grouping, TaskGrouping::Flat);
    assert!(saved.tabs.contains(&TabEntry::View(ViewEntry::Tasks)));
    assert_eq!(saved.active, Some(TabEntry::View(ViewEntry::Tasks)));

    // A second window over the same vault is a restart: the Tasks tab comes back
    // selected, on the saved filter and grouping.
    let (second, restarted) = open_shell(Some(root.clone()), cx);
    cx.run_until_parked();
    cx.update_window(second, |_, window, cx| {
        window.render_frame(cx);
        assert!(restarted.read(cx).tasks_selected());
        assert_eq!(restarted.read(cx).task_filter, TaskFilter::Done);
        assert_eq!(restarted.read(cx).task_grouping, TaskGrouping::Flat);
        assert_eq!(window.find("task-filter-done").selected(), Some(true));
        assert_eq!(
            window.find("task-3").label(),
            Some("[x] done task - alpha - 19 Nov")
        );
    })
    .expect("restored tasks");
}

#[gpui_kit::test]
fn a_missing_workspace_reads_as_today_by_project(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (_, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        assert_eq!(shell.read(cx).task_filter, TaskFilter::Today);
        assert_eq!(shell.read(cx).task_grouping, TaskGrouping::Project);
    });
}

#[gpui_kit::test]
fn the_picker_sets_and_clears_only_the_token(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let alpha = temp.path().join("alpha.md");
    let before = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // `d` keeps its key but opens the picker, not a text prompt.
        window.press("d", cx);
        assert!(shell.read(cx).palette.is_none());
        assert!(shell.read(cx).date_picker.is_some());
        window.render_frame(cx);
        assert!(window.try_find("date-picker").is_some());
        // Tomorrow is the second row.
        window.press("down", cx);
        window.press("enter", cx);
    })
    .expect("set the due date");
    cx.run_until_parked();

    let tomorrow = jiff::ZonedDateTime::now()
        .date()
        .tomorrow()
        .expect("tomorrow");
    let text = fs::read_to_string(&alpha).expect("alpha");
    assert!(
        text.contains(&format!("- [ ] alpha task 📅 {tomorrow} project: app\n")),
        "{text:?}"
    );
    assert!(text.contains("- [x] done task 📅 2026-11-19\n"), "{text:?}");
    assert!(cx.update(|cx| shell.read(cx).date_picker.is_none()));

    // The task left Overdue with its new date; its own filter finds it again.
    shell.update(cx, |shell, cx| {
        shell.set_task_filter(TaskFilter::Upcoming, cx)
    });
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
    assert_eq!(
        before.matches("📅").count(),
        cleared.matches("📅").count() + 1,
        "only the selected token changed"
    );
}

#[gpui_kit::test]
fn the_picker_picks_a_day_from_the_month_and_clears(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    // The task is due 2026-11-20, so the grid opens on that day.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        window.render_frame(cx);
        window.click("date-pick", cx);
        window.render_frame(cx);
        assert_eq!(window.find("date-month").label(), Some("November 2026"));
        window.click("date-next-month", cx);
        window.render_frame(cx);
        window.click("date-day-2026-12-02", cx);
    })
    .expect("pick a day");
    cx.run_until_parked();
    let text = fs::read_to_string(&alpha).expect("alpha");
    assert!(
        text.contains("- [ ] alpha task 📅 2026-12-02 project: app\n"),
        "{text:?}"
    );

    // A dated task offers No date; December 2026 is past, so it stays Overdue.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        window.render_frame(cx);
        // A dated task offers No date.
        window.click("date-clear", cx);
    })
    .expect("clear from the picker");
    cx.run_until_parked();
    let cleared = fs::read_to_string(&alpha).expect("alpha");
    assert!(
        cleared.contains("- [ ] alpha task project: app\n"),
        "{cleared:?}"
    );
}

#[gpui_kit::test]
fn the_picker_escape_and_backdrop_write_nothing(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let alpha = temp.path().join("alpha.md");
    let before = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        window.press("escape", cx);
        assert!(shell.read(cx).date_picker.is_none());
        window.press("d", cx);
        window.render_frame(cx);
        window.click("date-picker", cx);
        assert!(shell.read(cx).date_picker.is_none(), "the scrim closes it");
    })
    .expect("dismiss the picker");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), before);
}

#[gpui_kit::test]
fn the_picker_refuses_an_unsaved_note_and_stays_open(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let alpha = temp.path().join("alpha.md");
    let before = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("d", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).date_picker.is_some());
        assert_eq!(
            window.find("date-message").label(),
            Some(UNSAVED_DUE),
            "the refusal shows in the picker"
        );
    })
    .expect("refused");
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), before);
}

#[gpui_kit::test]
fn due_commands_are_offered_only_with_a_listed_task_in_reach(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    assert!(cx.update(|cx| shell.read(cx).task_commands().is_empty()));

    // Upcoming lists nothing here, so there is no row for a command to act on.
    open_tasks_tab(handle, cx);
    shell.update(cx, |shell, cx| {
        shell.set_task_filter(TaskFilter::Upcoming, cx)
    });
    assert!(cx.update(|cx| shell.read(cx).task_commands().is_empty()));

    shell.update(cx, |shell, cx| {
        shell.set_task_filter(TaskFilter::Overdue, cx)
    });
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
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);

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
    shell.update(cx, |shell, cx| shell.set_task_filter(TaskFilter::Done, cx));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let toggled = (0..6).any(|index| {
            window
                .try_find(format!("task-{index}"))
                .and_then(|row| row.label().map(str::to_owned))
                .is_some_and(|label| label == "[x] later task - alpha - high")
        });
        assert!(toggled, "the toggled row is listed as done");
        // The marker is a direct action: the view stays and no note opens.
        assert!(shell.read(cx).tasks_selected());
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("tasks-view").is_some());
    })
    .expect("marker stays in the view");
}

#[gpui_kit::test]
fn opening_a_task_row_keeps_it_selected(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    // beta's task is planned by its scheduled date, so a date filter lists it.
    open_tasks_filtered(handle, &shell, TaskFilter::Overdue, cx);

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

    open_tasks_tab(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("task-2").selected(), Some(true));
    })
    .expect("selection follows the click");
}

#[gpui_kit::test]
fn reloading_tasks_keeps_the_rows(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.load_tasks(window, cx));
        window.render_frame(cx);
        assert!(
            window.try_find("tasks-loading").is_none(),
            "the view dropped its rows for the loading state"
        );
        assert!(window.try_find("task-1").is_some());
    })
    .expect("reload tasks");

    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("task-1").is_some());
    })
    .expect("reloaded tasks");
}

#[test]
fn a_task_row_hides_its_source_only_for_the_inbox() {
    let inbox = task_record("Todo.md", "todo", "task", None, 0);
    let other = task_record("Inbox.md", "todo", "task", None, 0);
    let nested = task_record("Course/Todo.md", "todo", "task", None, 0);

    assert_eq!(task_context_text(&inbox, None, "Todo.md"), "");
    // The old default name is an ordinary note once the setting moves.
    assert_eq!(task_context_text(&other, None, "Todo.md"), "Inbox");
    assert_eq!(task_context_text(&nested, None, "Todo.md"), "Todo");
    assert_eq!(task_context_text(&other, None, "Inbox.md"), "");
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

    assert_eq!(cx.update(|cx| shell.read(cx).inbox.clone()), "Todo.md");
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

    assert_eq!(cx.update(|cx| shell.read(cx).inbox.clone()), "Inbox.md");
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
fn the_daily_note_is_created_once_and_opened_by_its_key(cx: &mut TestAppContext) {
    let vault = tempfile::tempdir().expect("temp vault");
    write(&vault.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(vault.path().to_path_buf()), cx);
    cx.run_until_parked();
    let today = jiff::ZonedDateTime::now().date();
    let daily = vault.path().join(format!("Daily/{today}.md"));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-alt-d", cx);
    })
    .expect("open the daily note");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(&daily).expect("daily"),
        format!("# {today}\n")
    );
    let active = cx.update(|cx| shell.read(cx).active_tab().map(|tab| tab.path.clone()));
    assert_eq!(
        active.as_deref(),
        Some(format!("Daily/{today}.md").as_str())
    );

    // A second press opens it without replacing what was written.
    write(&daily, "# kept\n");
    cx.update_window(handle, |_, window, cx| window.press("ctrl-alt-d", cx))
        .expect("press again");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&daily).expect("daily"), "# kept\n");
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
fn an_inbox_in_a_missing_folder_creates_its_folders(cx: &mut TestAppContext) {
    let vault = tempfile::tempdir().expect("temp vault");
    let config = tempfile::tempdir().expect("temp config");
    write(
        &vault.path().join(".ksic/settings.json"),
        r#"{"inbox":"Inbox/2026/inbox.md"}"#,
    );
    let (handle, shell) = open_shell_with_app_paths(vault.path(), config.path(), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.open_inbox(window, cx));
    })
    .expect("open inbox");
    cx.run_until_parked();
    assert!(vault.path().join("Inbox/2026/inbox.md").is_file());
}

#[gpui_kit::test]
fn the_selection_follows_its_task_when_a_reload_re_sorts(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("a.md"), "- [ ] first\n");
    write(&temp.path().join("b.md"), "- [ ] second\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);
    let selected_title = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let shell = shell.read(cx);
            let TaskList::Loaded(tasks) = &shell.tasks else {
                panic!("tasks loaded");
            };
            tasks[shell.task_selected].title.clone()
        })
    };
    shell.update(cx, |shell, _| {
        let TaskList::Loaded(tasks) = &shell.tasks else {
            panic!("tasks loaded");
        };
        shell.task_selected = tasks
            .iter()
            .position(|task| task.title == "second")
            .expect("second");
    });
    assert_eq!(selected_title(cx), "second");

    // Another app closes "first", which sorts it after "second".
    write(&temp.path().join("a.md"), "- [x] first\n");
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.load_tasks(window, cx));
    })
    .expect("reload");
    cx.run_until_parked();
    assert_eq!(selected_title(cx), "second");
}

#[gpui_kit::test]
fn opening_a_task_skips_a_heading_with_the_same_words(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("calls.md"),
        "# Call mom notes\n- [ ] Call mom\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("task-0", cx);
    })
    .expect("open task");
    cx.run_until_parked();
    let caret = shell.read_with(cx, |shell, cx| active_editor(shell).read(cx).cursor());
    assert_eq!(caret, "# Call mom notes\n- [ ] ".len());
}
