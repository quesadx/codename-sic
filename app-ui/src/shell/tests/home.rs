use super::*;

/// A vault for Home: two inbox items (one dated), a task due today, an event today, a
/// registered project and a few notes.
fn home_fixture() -> (TempDir, String) {
    let today = jiff::ZonedDateTime::now().date();
    let temp = tempfile::tempdir().expect("temp vault");
    write_registry(
        temp.path(),
        r#"{ "projects": [ { "path": "Projects/Sic" } ] }"#,
    );
    write(&temp.path().join("Projects/Sic/plan.md"), "# Plan\n");
    write(
        &temp.path().join("Inbox.md"),
        &format!("- [ ] Call mom\n- [ ] Pay rent 📅 {today}\n"),
    );
    write(
        &temp.path().join("alpha.md"),
        &format!("# Alpha\n\n- [ ] Write report 📅 {today}\n"),
    );
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:standup\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:{today}T090000\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
        ),
    );
    (temp, today.to_string())
}

fn open_home(vault: &Path, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
    let opened = open_home_shell(vault, ShellPaths::default(), cx);
    cx.run_until_parked();
    opened
}

#[gpui_kit::test]
fn with_nothing_to_restore_the_app_opens_home(cx: &mut TestAppContext) {
    let (temp, _) = home_fixture();
    let (handle, shell) = open_home(temp.path(), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).home_selected());
        assert_eq!(shell.read(cx).tabs.len(), 1);
        assert_eq!(shell.read(cx).note_count(), 0);
        assert!(window.try_find("home").is_some());
        assert_eq!(window.find("tab-home").selected(), Some(true));
        assert!(window.try_find("tab-close:view:home").is_some());
    })
    .expect("home on first launch");
}

#[gpui_kit::test]
fn home_of_an_empty_vault_offers_a_new_note_until_one_exists(cx: &mut TestAppContext) {
    let empty = tempfile::tempdir().expect("empty vault");
    let (handle, _) = open_home(empty.path(), cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("home-new-note").is_some());
    })
    .expect("empty home");

    let (temp, _) = home_fixture();
    let (handle, _) = open_home(temp.path(), cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("home-new-note").is_none());
    })
    .expect("home with notes");
}

#[gpui_kit::test]
fn a_task_load_error_on_home_offers_retry(cx: &mut TestAppContext) {
    let empty = tempfile::tempdir().expect("empty vault");
    let (handle, shell) = open_home(empty.path(), cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, _| {
            shell.tasks = TaskList::Error("index unavailable".to_owned());
        });
        window.render_frame(cx);
        assert_eq!(
            window.find("home-today-error").label(),
            Some("index unavailable")
        );
        window.click("home-today-error-retry", cx);
    })
    .expect("error on an empty Today");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("home-today-error").is_none());
        assert!(window.try_find("home-today-empty").is_some());
    })
    .expect("retried");
}

#[gpui_kit::test]
fn restored_tabs_are_not_overridden_by_home(cx: &mut TestAppContext) {
    let (temp, _) = home_fixture();
    write(
        &temp.path().join(".ksic/workspace.json"),
        r#"{ "tabs": ["alpha.md"], "active": "alpha.md" }"#,
    );
    let (handle, shell) = open_home(temp.path(), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!shell.read(cx).home_selected());
        assert!(shell.read(cx).home_index().is_none());
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        // Home is one rail click away.
        window.click("tab-home", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).home_selected());
        assert_eq!(shell.read(cx).note_count(), 1, "Home keeps the open note");
    })
    .expect("restored tabs");
}

#[gpui_kit::test]
fn home_shows_today_the_inbox_projects_notes_and_the_garden_link(cx: &mut TestAppContext) {
    let (temp, _) = home_fixture();
    let (handle, _) = open_home(temp.path(), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Today: the event first, then the tasks due today, as shared item rows.
        let today = window.find("home-today");
        let today = today.label().expect("today");
        assert!(today.starts_with("Today - 3 items"), "{today:?}");
        assert!(
            window
                .find("home-event-0")
                .label()
                .is_some_and(|label| label.contains("Standup"))
        );
        // The inbox: only the open, undated, inbox item.
        assert_eq!(window.find("home-inbox").label(), Some("Inbox - 1 task"));
        assert!(window.try_find_by_label("[ ] Call mom").is_some());
        assert!(window.try_find_by_label("[ ] Pay rent").is_none());
        assert_eq!(
            window.find("home-projects").label(),
            Some("Recent projects - ")
        );
        assert_eq!(window.find("home-project-0").label(), Some("Sic"));
        assert!(window.try_find("home-notes").is_some());
        assert!(window.try_find("home-note-0").is_some());
        assert_eq!(window.find("home-garden").label(), Some("Open garden"));
    })
    .expect("home sections");
}

#[gpui_kit::test]
fn the_inbox_card_toggles_dates_and_opens_the_source(cx: &mut TestAppContext) {
    let (temp, _) = home_fixture();
    let inbox = temp.path().join("Inbox.md");
    let (handle, shell) = open_home(temp.path(), cx);
    cx.run_until_parked();

    // The date button opens the shared picker for that task.
    let index = cx.update(|cx| {
        let TaskList::Loaded(tasks) = &shell.read(cx).tasks else {
            panic!("tasks not loaded");
        };
        tasks
            .iter()
            .position(|task| task.title == "Call mom")
            .expect("inbox task")
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(format!("inbox-date-{index}"), cx);
        window.render_frame(cx);
        assert!(shell.read(cx).date_picker.is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).date_picker.is_none());
        // The marker toggles the task in the inbox note.
        window.click(format!("task-toggle-{index}"), cx);
    })
    .expect("date and toggle");
    cx.run_until_parked();
    assert!(
        fs::read_to_string(&inbox)
            .expect("inbox")
            .starts_with("- [x] Call mom"),
        "the toggle writes the inbox note"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("home-inbox").is_none(),
            "a done item leaves the queue"
        );
    })
    .expect("inbox empties");

    // The row opens its source.
    let dated = cx.update(|cx| {
        let TaskList::Loaded(tasks) = &shell.read(cx).tasks else {
            panic!("tasks not loaded");
        };
        tasks
            .iter()
            .position(|task| task.title == "Pay rent")
            .expect("dated inbox task")
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(format!("task-{dated}"), cx);
    })
    .expect("open the source");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("Inbox.md"));
        assert!(!shell.read(cx).home_selected());
    })
    .expect("source opened");
}

#[gpui_kit::test]
fn home_links_open_projects_notes_and_the_garden(cx: &mut TestAppContext) {
    let (temp, _) = home_fixture();
    let (handle, shell) = open_home(temp.path(), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("home-project-0", cx);
    })
    .expect("open the project");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).selected_project(), Some("Projects/Sic"));
        window.click("tab-home", cx);
    })
    .expect("back home");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("home-garden", cx);
    })
    .expect("open the garden");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).garden_selected());
        window.click("tab-home", cx);
        window.render_frame(cx);
        window.click("home-note-0", cx);
    })
    .expect("open a recent note");
    cx.run_until_parked();
    cx.update(|cx| assert!(shell.read(cx).active_tab().is_some()));
}

#[gpui_kit::test]
fn the_right_panel_hides_on_a_view_tab_and_returns_with_its_state(cx: &mut TestAppContext) {
    let temp = link_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    open_right_panel(handle, &shell, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_some());
        // A view tab hides it without closing it.
        window.click("tab-tasks", cx);
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_none());
        assert!(shell.read(cx).layout.right_panel);
        window.click("tab-home", cx);
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_none());
        // Back on the note, the same open state returns.
        window.click(0usize, cx);
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_some());
        // Closing it is the one way to lose it; it stays mounted while the
        // width collapses, then unmounts when the motion figure finishes.
        shell.update(cx, |shell, cx| shell.toggle_right_panel(window, cx));
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_some());
    })
    .expect("hide and return");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_none());
    })
    .expect("right panel gone");
}

#[gpui_kit::test]
fn the_outline_lists_headings_and_jumps_to_one(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let text = "# One\n\nbody\n\n## Two\n\nmore\n";
    write(&temp.path().join("alpha.md"), text);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_right_panel(handle, &shell, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("panel-tab-outline", cx);
        window.render_frame(cx);
        assert_eq!(window.find("outline-0").label(), Some("One"));
        assert_eq!(window.find("outline-1").label(), Some("Two"));
        window.click("outline-1", cx);
        window.render_frame(cx);
    })
    .expect("jump to a heading");
    let caret = cx.update(|cx| active_editor(shell.read(cx)).read(cx).cursor());
    assert_eq!(caret, text.find("## Two").expect("heading"));
}

#[gpui_kit::test]
fn the_events_tab_lists_events_linked_to_the_note_or_its_folder_once_each(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Course/Week 3.md"), "# Week 3\n");
    let event = |uid: &str, start: &str, link: &str, extra: &str| {
        format!(
            "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\nDTSTART:{start}\r\n\
             SUMMARY:{uid}\r\nX-SIC-LINK:{link}\r\n{extra}END:VEVENT\r\n"
        )
    };
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\n{}{}{}END:VCALENDAR\r\n",
            event(
                "Lecture",
                "20990104T100000",
                "Course",
                "RRULE:FREQ=WEEKLY;COUNT=3\r\n"
            ),
            event("Exam", "20990630T140000", "Course/Week 3.md", ""),
            event("Elsewhere", "20990105T100000", "Other", ""),
        ),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("Course/Week 3.md".into(), OpenMode::NewTab, window, cx)
        });
    })
    .expect("open the note");
    cx.run_until_parked();
    open_right_panel(handle, &shell, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("panel-tab-events", cx);
    })
    .expect("open the Events tab");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let first = window
            .find("panel-event-0")
            .label()
            .expect("first")
            .to_owned();
        let second = window
            .find("panel-event-1")
            .label()
            .expect("second")
            .to_owned();
        assert!(first.ends_with("10:00 - Lecture"), "{first}");
        assert!(second.ends_with("14:00 - Exam"), "{second}");
        assert!(window.try_find("panel-event-2").is_none());
    })
    .expect("one row per event, soonest first");
}

#[gpui_kit::test]
fn the_right_panel_moves_its_width_on_the_one_figure(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let full = px(scale::SIDEBAR * 16.);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).right_panel_motion.is_none());
        assert!(window.try_find("right-panel").is_none());
        shell.update(cx, |shell, cx| shell.toggle_right_panel(window, cx));
        window.render_frame(cx);
        assert!(shell.read(cx).layout.right_panel);
        assert_eq!(shell.read(cx).right_panel_motion, Some(1));
        assert!(window.try_find("right-panel").is_some());
    })
    .expect("open the panel");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let width = window.find("right-panel").bounds().size.width;
        assert!(
            width > px(0.) && width < full,
            "the panel gives its width over time: {width:?} of {full:?}"
        );
    })
    .expect("mid-open");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).right_panel_motion, None);
        assert_eq!(window.find("right-panel").bounds().size.width, full);

        window.click("panel-close", cx);
        assert!(!shell.read(cx).layout.right_panel);
        assert_eq!(shell.read(cx).right_panel_motion, Some(1));
        assert!(window.try_find("right-panel").is_some());
    })
    .expect("close from the panel");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let width = window.find("right-panel").bounds().size.width;
        assert!(
            width > px(0.) && width < full,
            "the panel gives its width back as it closes: {width:?}"
        );
    })
    .expect("mid-close");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).right_panel_motion, None);
        assert!(window.try_find("right-panel").is_none());

        // A second toggle during the close bumps the sequence and wins.
        shell.update(cx, |shell, cx| shell.toggle_right_panel(window, cx));
        window.render_frame(cx);
        assert_eq!(shell.read(cx).right_panel_motion, Some(1));
        assert!(shell.read(cx).layout.right_panel);
        shell.update(cx, |shell, cx| shell.toggle_right_panel(window, cx));
        assert_eq!(shell.read(cx).right_panel_motion, Some(2));
        window.render_frame(cx);
    })
    .expect("start a close");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_some());
        shell.update(cx, |shell, cx| shell.toggle_right_panel(window, cx));
        assert_eq!(shell.read(cx).right_panel_motion, Some(3));
        assert!(shell.read(cx).layout.right_panel);
        window.render_frame(cx);
    })
    .expect("re-open during close");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).right_panel_motion,
            Some(3),
            "the old close timer must not clear the new toggle"
        );
        assert!(window.try_find("right-panel").is_some());
    })
    .expect("old timer ignored");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).right_panel_motion, None);
        assert_eq!(window.find("right-panel").bounds().size.width, full);
    })
    .expect("settled open");
}

#[gpui_kit::test]
fn the_right_panel_toggles_from_the_view_menu_and_the_palette(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        window.click("menu-view-right-panel", cx);
        assert!(shell.read(cx).layout.right_panel);
        assert_eq!(shell.read(cx).right_panel_motion, Some(1));
    })
    .expect("view menu opens the panel");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("right-panel").bounds().size.width, px(248.));
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette.state.update(cx, |state, cx| {
                    state.set_query("Toggle backlinks, outline and events", window, cx)
                });
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("palette command");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!shell.read(cx).layout.right_panel);
        assert_eq!(shell.read(cx).right_panel_motion, Some(1));
        assert!(shell.read(cx).palette.is_none());
    })
    .expect("palette closes the panel");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).right_panel_motion, None);
        assert!(window.try_find("right-panel").is_none());
    })
    .expect("panel gone");
}

#[gpui_kit::test]
fn the_right_panel_yields_to_narrow_windows_and_view_tabs_without_motion(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_right_panel(handle, &shell, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_some());
        window.resize(size(px(640.), px(520.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        assert!(shell.read(cx).layout.right_panel);
        assert_eq!(shell.read(cx).right_panel_motion, None);
        assert!(
            window.try_find("right-panel").is_none(),
            "the panel yields instantly when the window is too narrow"
        );
        window.resize(size(px(900.), px(620.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        assert_eq!(shell.read(cx).right_panel_motion, None);
        assert_eq!(
            window.find("right-panel").bounds().size.width,
            px(scale::SIDEBAR * 16.),
            "it returns settled, without animating"
        );

        window.click("tab-tasks", cx);
        window.render_frame(cx);
        assert!(window.try_find("right-panel").is_none());
        assert_eq!(shell.read(cx).right_panel_motion, None);
    })
    .expect("narrow window and view tab");
}

#[gpui_kit::test]
fn a_restored_right_panel_paints_settled_on_the_first_frame(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let state = tempfile::tempdir().expect("state dir");
    write(
        &state.path().join("layout"),
        "sidebar=1\nstatus_bar=1\nreadable_width=1\nright_panel=1\nprops_open=1\nsmooth_scroll=1\nsidebar_side=left\n",
    );
    let (handle, shell) = open_shell_with_paths(
        Some(temp.path().to_path_buf()),
        ShellPaths {
            zoom: Some(state.path().join("zoom")),
            ..Default::default()
        },
        cx,
    );
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).right_panel_motion, None);
        assert_eq!(
            window.find("right-panel").bounds().size.width,
            px(scale::SIDEBAR * 16.)
        );
    })
    .expect("restored panel");
}
