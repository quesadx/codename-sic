use super::*;

#[gpui_kit::test]
fn the_calendar_is_a_tab_that_survives_note_switches(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-title").is_some());
        assert!(window.try_find("tab-close:view:calendar").is_some());
        // The note tab hides the calendar; its own tab stays in the strip.
        window.click(0usize, cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-title").is_none());
        assert!(window.try_find("tab-close:view:calendar").is_some());
        // Clicking the calendar tab brings it back.
        window.click(1usize, cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-title").is_some());
    })
    .expect("switch between note and calendar tabs");

    assert!(cx.update(|cx| shell.read(cx).calendar_tab().is_some()));
    assert!(cx.update(|cx| shell.read(cx).view_active()));
}

#[gpui_kit::test]
fn the_sidebar_never_changes_the_calendar_surface(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    // The rail toggle shows and hides the sidebar; the calendar stays on the surface.
    for visible in [false, true] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("rail-sidebar", cx);
            window.render_frame(cx);
            assert!(
                window.try_find("calendar-title").is_some(),
                "the sidebar toggle hid the calendar"
            );
            assert!(window.try_find("tab-close:view:calendar").is_some());
            assert_eq!(window.find("tab-calendar").selected(), Some(true));
            assert_eq!(shell.read(cx).layout.sidebar, visible);
            assert!(shell.read(cx).view_active(), "the toggle closed it");
            assert_eq!(
                active_path(shell.read(cx)).as_deref(),
                Some("note.md"),
                "the toggle replaced the note"
            );
        })
        .expect("sidebar toggle");
        cx.run_until_parked();
        cx.executor().advance_clock(motion::ENTER * 4);
    }

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            !shell.read(cx).view_active(),
            "Escape must close the calendar"
        );
        assert!(window.try_find("calendar-title").is_none());

        window.press("ctrl-shift-c", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).view_active(), "ctrl-shift-c must reopen it");
        assert!(window.try_find("calendar-title").is_some());
        window.press("ctrl-shift-c", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).view_active(), "ctrl-shift-c must close it");
        assert!(window.try_find("calendar-title").is_none());
    })
    .expect("escape and close");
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
        assert!(
            shell.read(cx).calendar_tab().is_some(),
            "the dashboard stays"
        );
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
        assert!(shell.read(cx).calendar_tab().is_some());
        assert!(shell.read(cx).view_active());
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("quit-prompt").is_some());

        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).calendar_tab().is_some());
        assert!(shell.read(cx).view_active());
        assert!(!shell.read(cx).quit_prompt_open);
    })
    .expect("quit dialog over the calendar");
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
        assert!(window.try_find("calendar-day-panel").is_some());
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
        // The grid cell and the Day panel both list the timed event.
        assert_eq!(window.find_all_by_label("09:00 Standup").len(), 2);
        // The series repeats on every matching day the grid shows; how many depends on today.
        assert!(window.find_all_by_label("12:00 ↻ Weekly").len() > 1);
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

        // Today holds three events, which a month cell lists whole: no `+n`.
        assert!(window.try_find(format!("calendar-more-{today}")).is_none());
        window.press("w", cx);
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
        assert!(window.try_find("calendar-day-panel").is_some());
        assert!(shell.read(cx).calendar_surface());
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

        // The sidebar toggle keeps the calendar surface; the explicit close does not.
        window.click("rail-sidebar", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_some());
        assert!(window.try_find("tab-close:view:calendar").is_some());
        window.press("ctrl-shift-c", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar").is_none());
        assert!(window.try_find("note-editor").is_some());
    })
    .expect("calendar pane from the toolbar");
}

#[gpui_kit::test]
fn calendar_week_columns_list_due_tasks_beside_events(cx: &mut TestAppContext) {
    let (temp, today) = calendar_task_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.click("calendar-week", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-week-grid").is_some());
        assert_eq!(
            window.find(format!("calendar-task-{today}-0")).label(),
            Some("[ ] today task")
        );
    })
    .expect("week view lists due tasks");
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
        // The month cell lists the events first, then a due task, and counts the rest.
        assert_eq!(
            window.find(format!("calendar-task-{today}-0")).label(),
            Some("[ ] today task")
        );
        assert!(
            window
                .try_find(format!("calendar-task-{today}-1"))
                .is_none(),
            "a cell lists three items, not four"
        );
        assert_eq!(
            window.find(format!("calendar-more-{today}")).label(),
            Some("+1 more")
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
    assert!(!cx.update(|cx| shell.read(cx).view_active()));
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
    assert!(cx.update(|cx| shell.read(cx).calendar_surface()));
}

#[gpui_kit::test]
fn a_long_task_title_keeps_its_row_in_the_day_panel(cx: &mut TestAppContext) {
    let today = jiff::ZonedDateTime::now().date();
    let temp = tempfile::tempdir().expect("temp vault");
    let long = "Write the tokenizer and the parser for the compiler course project \
                before the review with the whole team on Friday";
    write(
        &temp.path().join("tasks.md"),
        &format!("- [ ] {long} 📅 {today}\n- [ ] short 📅 {today}\n"),
    );
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rem = window.rem_size();
        // The title keeps the line; the metadata drops under it instead of cutting it.
        let long_row = window.find("calendar-day-task-0");
        assert_eq!(
            long_row.bounds().size.height,
            rem * item_row::item_row_height(true)
        );
        assert!(
            long_row.label().is_some_and(|label| label.contains(long)),
            "the row names the whole title"
        );
        assert_eq!(
            window.find("calendar-day-task-1").bounds().size.height,
            rem * item_row::item_row_height(false)
        );
        let header = window
            .find("calendar-day-header")
            .label()
            .expect("day header")
            .to_owned();
        assert!(header.contains("2 open tasks"), "{header:?}");
    })
    .expect("long title in the Day panel");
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
        // On a Sunday tomorrow opens the next week, so its pill is not in this grid.
        let continued = usize::from(calendar_view::week_days(today).contains(&next));
        assert_eq!(window.find_all_by_label("Offsite").len(), 2);
        assert_eq!(window.find_all_by_label("↳ Offsite").len(), continued);
        assert_eq!(
            shell.read(cx).calendar_tab().map(|view| view.span),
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
    // An index path that is a directory cannot be opened, so the task load fails.
    let index = tempfile::tempdir().expect("index dir");
    let (handle, _) = open_shell_with_index(
        Some(temp.path().to_path_buf()),
        index.path().to_path_buf(),
        cx,
    );
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let error = window.find("calendar-task-error");
        assert!(
            error
                .label()
                .is_some_and(|error| error.contains("unable to open")),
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
        assert!(window.try_find("calendar-day-error").is_some());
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
    assert!(cx.update(|cx| shell.read(cx).calendar_surface()));

    run(handle, "new calendar event", cx);
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.calendar_surface());
        assert!(shell.calendar_editor.is_some());
    });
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
        // A vault with no event still shows the calendar, with New event in its header.
        assert!(window.try_find("calendar-month-grid").is_some());
        assert!(window.try_find("calendar-new").is_some());
        assert!(window.try_find("calendar-day-empty").is_some());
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

/// A vault whose `calendar/` exists but holds no event still shows the grid: an empty
/// calendar is a calendar, not a separate screen.
#[gpui_kit::test]
fn calendar_with_an_empty_folder_still_shows_the_grid(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    fs::create_dir_all(temp.path().join("calendar")).expect("calendar folder");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-month-grid").is_some());
        assert!(window.try_find("calendar-new").is_some());
        assert!(window.try_find("calendar-day-empty").is_some());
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
        assert!(
            window.try_find("calendar-editor-date-icon").is_some(),
            "the date field shows that it opens a picker"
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
        // Start and End share the second cell, so the pair spans the Date column.
        let end = window.find("calendar-editor-end").bounds();
        assert_eq!(time.top(), end.top(), "start and end share a row");
        assert!(time.right() < end.left(), "end follows the start");
        assert_eq!(date.right(), end.right(), "the pair spans the date's width");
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
        // secondary-a is select-all everywhere; ctrl-a is line start on macOS.
        window.press("secondary-a", cx);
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
    // Delete is recoverable: the file moves to the trash, as notes do.
    assert!(!created.exists());
    let trashed = temp
        .path()
        .join(".trash")
        .join(created.file_name().expect("file name"));
    assert!(trashed.exists(), "{}", trashed.display());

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

#[gpui_kit::test]
fn calendar_editor_validates_and_saves_an_end_time(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    let set_times = |start: &'static str, end: &'static str| {
        let shell = shell.clone();
        move |window: &mut Window, cx: &mut App| {
            shell.update(cx, |shell, cx| {
                let editor = shell.calendar_editor.as_ref().expect("editor");
                editor
                    .time
                    .update(cx, |state, cx| state.set_value(start, window, cx));
                editor
                    .end
                    .update(cx, |state, cx| state.set_value(end, window, cx));
            });
        }
    };

    // An end equal to the start keeps the form open with the reason.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.render_frame(cx);
        window.input("Standup", cx);
        set_times("09:00", "09:00")(window, cx);
        window.press("enter", cx);
    })
    .expect("refused end");
    cx.update(|cx| {
        let editor = shell.read(cx).calendar_editor.as_ref().expect("form stays");
        assert_eq!(
            editor.message.as_deref(),
            Some("The end must differ from the start.")
        );
    });

    cx.update_window(handle, |_, window, cx| {
        set_times("09:00", "09:45")(window, cx);
        window.press("enter", cx);
    })
    .expect("saved end");
    cx.run_until_parked();

    let saved = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar dir")
        .map(|entry| fs::read_to_string(entry.expect("entry").path()).expect("event text"))
        .find(|text| text.contains("SUMMARY:Standup"))
        .expect("saved event");
    assert!(saved.contains("T090000"), "{saved}");
    assert!(
        saved.contains("DTEND:") && saved.contains("T094500"),
        "{saved}"
    );

    // An end before the start is the next day's, so 22:00-01:00 is overnight.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.render_frame(cx);
        window.input("Night shift", cx);
        set_times("22:00", "01:00")(window, cx);
        window.press("enter", cx);
    })
    .expect("saved overnight end");
    cx.run_until_parked();
    let saved = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar dir")
        .map(|entry| fs::read_to_string(entry.expect("entry").path()).expect("event text"))
        .find(|text| text.contains("SUMMARY:Night shift"))
        .expect("saved overnight event");
    assert!(
        saved.contains("DTSTART:") && saved.contains("T220000"),
        "{saved}"
    );
    assert!(
        saved.contains("DTEND:")
            && saved
                .split("DTEND:")
                .nth(1)
                .is_some_and(|end| end.contains("T010000")),
        "{saved}"
    );
}

#[gpui_kit::test]
fn calendar_editor_sets_and_clears_repeat_reminder_and_end(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    let saved = || {
        fs::read_dir(temp.path().join("calendar"))
            .expect("calendar dir")
            .map(|entry| fs::read_to_string(entry.expect("entry").path()).expect("event text"))
            .find(|text| text.contains("SUMMARY:Lab"))
            .expect("saved event")
    };
    let set = |time: &'static str, end: &'static str, repeat, reminder| {
        let shell = shell.clone();
        move |window: &mut Window, cx: &mut App| {
            shell.update(cx, |shell, cx| {
                let editor = shell.calendar_editor.as_mut().expect("editor");
                editor
                    .time
                    .update(cx, |state, cx| state.set_value(time, window, cx));
                editor
                    .end
                    .update(cx, |state, cx| state.set_value(end, window, cx));
                // What a menu row does when clicked.
                editor.repeat.picked = Some(repeat);
                editor.reminder.picked = Some(reminder);
            });
        }
    };

    // An all-day event cannot take a reminder: it would never fire.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.render_frame(cx);
        window.input("Lab", cx);
        set("", "", None, Some(15))(window, cx);
        window.press("enter", cx);
    })
    .expect("all-day reminder");
    cx.update(|cx| {
        let editor = shell.read(cx).calendar_editor.as_ref().expect("form stays");
        assert_eq!(
            editor.message.as_deref(),
            Some("A reminder needs a start time.")
        );
    });

    // Spoken times, a weekly repeat and a reminder land in the file.
    cx.update_window(handle, |_, window, cx| {
        set("2pm", "3:30 PM", Some(Frequency::Weekly), Some(15))(window, cx);
        window.press("enter", cx);
    })
    .expect("saved");
    cx.run_until_parked();
    let text = saved();
    assert!(
        text.contains("T140000") && text.contains("T153000"),
        "{text}"
    );
    assert!(text.contains("RRULE:FREQ=WEEKLY"), "{text}");
    assert!(text.contains("TRIGGER:-PT15M"), "{text}");

    // Reopened, the menus name what the file holds.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("calendar-editor-repeat-pick").label(),
            Some("Repeat, Every week")
        );
        assert_eq!(
            window.find("calendar-editor-reminder-pick").label(),
            Some("Reminder, 15 min before")
        );
        set("14:00", "", None, None)(window, cx);
        window.press("enter", cx);
    })
    .expect("cleared");
    cx.run_until_parked();
    let text = saved();
    assert!(
        !text.contains("RRULE") && !text.contains("VALARM"),
        "{text}"
    );
    assert!(!text.contains("DTEND"), "{text}");
}

#[gpui_kit::test]
fn an_untouched_form_keeps_foreign_alarms_and_rules(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let today = jiff::ZonedDateTime::now()
        .date()
        .strftime("%Y%m%d")
        .to_string();
    let original = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//other//EN\r\nBEGIN:VEVENT\r\n\
         UID:foreign@example.com\r\nDTSTAMP:20261120T120000Z\r\nDTSTART:{today}T090000\r\n\
         SUMMARY:Lab\r\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE\r\nBEGIN:VALARM\r\n\
         ACTION:DISPLAY\r\nTRIGGER:-PT7M\r\nDESCRIPTION:Soon\r\nEND:VALARM\r\nBEGIN:VALARM\r\n\
         ACTION:AUDIO\r\nTRIGGER:-PT1M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    );
    write(&temp.path().join("calendar/foreign.ics"), &original);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let opened = shell.update(cx, |shell, cx| {
            shell.edit_calendar_event("foreign.ics", "foreign@example.com".into(), window, cx);
            shell.calendar_editor.is_some()
        });
        assert!(opened);
        window.render_frame(cx);
        // A weekday set and interval is no menu choice: the form names it Custom and
        // leaves it untouched.
        assert_eq!(
            window.find("calendar-editor-repeat-pick").label(),
            Some("Repeat, Custom")
        );
        assert_eq!(
            window.find("calendar-editor-reminder-pick").label(),
            Some("Reminder, Custom")
        );
        window.click("calendar-editor-save", cx);
    })
    .expect("saved untouched");
    cx.run_until_parked();
    let text = fs::read_to_string(temp.path().join("calendar/foreign.ics")).expect("text");
    assert!(
        text.contains("INTERVAL=2") && text.contains("BYDAY=MO,WE"),
        "{text}"
    );
    assert!(
        text.contains("TRIGGER:-PT7M") && text.contains("ACTION:AUDIO"),
        "{text}"
    );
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
    write(&temp.path().join("Sic/a.md"), "# A\n");
    write_registry(temp.path(), r#"{ "projects": [ { "path": "Sic" } ] }"#);
    let (_, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        let groups = shell.link_choices(None);
        let titles: Vec<_> = groups.iter().map(|group| group.title.to_string()).collect();
        assert_eq!(titles, ["Projects", "Open notes", "All notes"]);
        assert_eq!(groups[0].items, ["Sic"]);
        let active = shell.active_note_path().expect("an active tab");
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
            window.find("calendar-day-event-0-meta").label(),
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
fn event_links_open_the_project_that_owns_the_path(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Uni/CS101/a.md"), "# A\n");
    write_registry(
        temp.path(),
        r#"{ "projects": [ { "path": "Uni" }, { "path": "Uni/CS101" } ] }"#,
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // Before the project list loads, the registry read directly gives the same answer.
    cx.update(|cx| {
        assert_eq!(
            shell.read(cx).nearest_project_folder("Uni/CS101/notes"),
            Some("Uni/CS101".to_owned()),
            "the longest project folder owns the path"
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
            Some("Uni/CS101".to_owned()),
            "the loaded list agrees"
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
    write_registry(
        temp.path(),
        r#"{ "projects": [ { "path": "Uni/2026-fall/CS101" } ] }"#,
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
    assert!(!cx.update(|cx| shell.read(cx).view_active()));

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
        cx.update(|cx| shell.read(cx).project_tab()),
        Some("Uni/2026-fall/CS101".to_owned())
    );
    // The page opens as its own tab; the calendar it was opened from stays in the
    // strip instead of being replaced (D-0045: one tab per view, no shared slot).
    assert!(cx.update(|cx| shell.read(cx).view_active()));
    assert!(cx.update(|cx| shell.read(cx).calendar_tab().is_some()));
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
            .calendar_tab()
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
                .calendar_tab()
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
        // The overlay covers the link button; the guard answers any other request.
        window.click("calendar-day-event-link-0", cx);
        shell.update(cx, |shell, cx| {
            shell.open_event_link("target.md", window, cx);
        });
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
                .calendar_tab()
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
            shell.calendar_tab().expect("calendar").notice.is_none(),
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
            Some("Series - edits apply to every occurrence")
        );
    })
    .expect("series line");
}

#[gpui_kit::test]
fn calendar_editor_validates_and_creates_the_missing_folder(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("calendar-month-grid").is_some());
        window.press("n", cx);
        window.render_frame(cx);

        // An empty title keeps the overlay open with its message.
        window.click("calendar-editor-save", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("validation message")
            .to_owned();
        assert!(message.contains("title"), "{message}");
    })
    .expect("invalid event");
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
        assert!(notice.contains("Imported 1 event"), "notice was {notice:?}");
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
fn deleting_an_event_from_its_row_moves_it_to_the_trash(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    write(
        &temp.path().join("calendar/standup.ics"),
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
         BEGIN:VEVENT\r\nUID:standup@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
         DTSTART:20261125T090000\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
         END:VCALENDAR\r\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.delete_calendar_item("standup.ics", "standup@example.com", window, cx);
        });
    })
    .expect("row delete");
    cx.run_until_parked();

    assert!(!temp.path().join("calendar/standup.ics").exists());
    assert!(temp.path().join(".trash/standup.ics").exists());
    cx.update(|cx| {
        let message = shell
            .read(cx)
            .notes_notice
            .clone()
            .expect("trash notice")
            .message;
        assert!(
            message.contains("Standup") && message.contains("trash"),
            "{message}"
        );
    });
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
        assert!(message.contains("shares its file"), "{message:?}");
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
            .calendar_tab()
            .and_then(|view| view.message.clone())
            .expect("edit refusal")
    });
    assert!(message.contains("moved occurrences"), "{message:?}");
}

#[gpui_kit::test]
fn skipping_one_occurrence_removes_that_day_and_keeps_the_series(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    write(
        &temp.path().join("calendar/weekly.ics"),
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
         BEGIN:VEVENT\r\nUID:series\r\nDTSTAMP:20260101T000000Z\r\n\
         DTSTART:20261125T100000\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nSUMMARY:Series\r\n\
         END:VEVENT\r\nEND:VCALENDAR\r\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            let skipped = jiff::civil::date(2026, 12, 2).at(10, 0, 0, 0);
            shell.skip_calendar_occurrence("weekly.ics", "series", skipped, window, cx);
        });
    })
    .expect("skip");
    cx.run_until_parked();

    let text = fs::read_to_string(temp.path().join("calendar/weekly.ics")).expect("resource");
    assert_eq!(text.matches("EXDATE").count(), 1, "{text}");
    cx.update(|cx| {
        let CalendarLoad::Loaded(data) = &shell.read(cx).calendar_data else {
            panic!("calendar not loaded");
        };
        let days = |day| data.events_on(day).count();
        assert_eq!(days(jiff::civil::date(2026, 11, 25)), 1);
        assert_eq!(days(jiff::civil::date(2026, 12, 2)), 0);
        assert_eq!(days(jiff::civil::date(2026, 12, 9)), 1);
    });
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
        assert!(shell.read(cx).calendar_surface());
    })
    .expect("draft kept");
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
        let tab = shell.notes().next().expect("note tab");
        assert!(!tab.preview, "f5 must not flip the hidden note to preview");
        assert!(tab.is_dirty(cx), "the hidden note keeps its unsaved buffer");
    });
}

#[test]
fn calendar_week_label_names_the_start_year_when_the_week_crosses_new_year() {
    let days = calendar_view::week_days(jiff::civil::date(2027, 1, 1));
    assert_eq!(days.first(), Some(&jiff::civil::date(2026, 12, 28)));
    let label = calendar_view::week_label(&days);
    assert!(label.contains("2026") && label.contains("2027"), "{label}");

    // A week inside one year keeps the short start form.
    let inside = calendar_view::week_days(jiff::civil::date(2026, 11, 25));
    assert_eq!(calendar_view::week_label(&inside), "23 Nov - 29 Nov 2026");
}

#[gpui_kit::test]
fn a_calendar_draft_survives_a_day_panel_click(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.input("Draft", cx);
        // The form's overlay covers the Day panel, so its rows cannot replace the
        // draft; the editor's own guard refuses the same request from anywhere else.
        window.click("calendar-day-event-0", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        assert!(window.try_find("calendar-editor-message").is_none());
        shell.update(cx, |shell, cx| {
            shell.edit_calendar_event("one.ics", "all-day".to_owned(), window, cx);
        });
        window.render_frame(cx);
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("draft refusal")
            .to_owned();
        assert!(message.contains("Save or cancel"), "{message:?}");
    })
    .expect("a covered click keeps the draft");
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

#[gpui_kit::test]
fn view_menu_checks_the_showing_pane_while_the_calendar_tab_stays_open(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    open_tasks_tab(handle, cx);
    assert!(
        cx.update(|cx| shell.read(cx).calendar_tab().is_some()),
        "the calendar tab stays open"
    );
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(window.find("menu-view-tasks").selected(), Some(true));
        assert_eq!(window.find("menu-view-calendar").selected(), Some(false));

        // Picking another lens takes the check from the Tasks tab, which stays open.
        window.click("menu-view-projects", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("menu-view").is_none(),
            "running a row folds the strip"
        );
    })
    .expect("pick projects");
    reveal_menu_bar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(window.find("menu-view-projects").selected(), Some(true));
        assert_eq!(window.find("menu-view-tasks").selected(), Some(false));
    })
    .expect("view menu checks");
}

#[gpui_kit::test]
fn closing_the_view_tab_index_closes_the_dashboard(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("tab-close:view:calendar").is_some());
        let view_index = shell.read(cx).view_tab_index().expect("the view tab");
        shell.update(cx, |shell, cx| shell.close_tab(view_index, window, cx));
        window.render_frame(cx);
        assert!(shell.read(cx).calendar_tab().is_none());
        assert!(!shell.read(cx).view_active());
        assert!(window.try_find("tab-close:view:calendar").is_none());
        assert!(window.try_find("note-editor").is_some());
    })
    .expect("close the view tab");
}

#[gpui_kit::test]
fn the_calendar_header_keeps_every_action_at_the_minimum_window(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    // The category filter is the widest action; the header must still fit it.
    let events = temp.path().join("calendar/one.ics");
    let text = app_core::fs::read_to_string(&events).expect("fixture calendar");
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
        for action in ["calendar-new", "calendar-month", "calendar-week"] {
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
fn the_event_form_takes_its_date_from_the_shared_picker(cx: &mut TestAppContext) {
    let (temp, today, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    let tomorrow = today.tomorrow().expect("tomorrow");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("n", cx);
        window.render_frame(cx);
        window.input("Review", cx);
        // The form opens on the selected day and offers the picker, not a text field.
        assert_eq!(
            shell
                .read(cx)
                .calendar_editor
                .as_ref()
                .map(|form| form.date),
            Some(today)
        );
        window.click("calendar-editor-date-pick", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).date_picker.is_some());
        // An event always has a day, so there is no "No date" row.
        assert!(window.try_find("date-clear").is_none());
        window.click("date-tomorrow", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).date_picker.is_none());
        assert_eq!(
            shell
                .read(cx)
                .calendar_editor
                .as_ref()
                .map(|form| form.date),
            Some(tomorrow),
            "the form keeps the chosen day and its draft"
        );
        assert!(window.try_find("calendar-editor").is_some());

        // Escape closes the picker alone, not the form under it.
        window.click("calendar-editor-date-pick", cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).date_picker.is_none());
        assert!(window.try_find("calendar-editor").is_some());

        window.click("calendar-editor-save", cx);
    })
    .expect("pick the event date");
    cx.run_until_parked();

    let saved = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar folder")
        .filter_map(Result::ok)
        .map(|entry| fs::read_to_string(entry.path()).unwrap_or_default())
        .find(|text| text.contains("SUMMARY:Review"))
        .expect("the new event");
    assert!(
        saved.contains(&tomorrow.strftime("%Y%m%d").to_string()),
        "{saved}"
    );
}

#[gpui_kit::test]
fn the_calendar_day_panel_works_by_keyboard(cx: &mut TestAppContext) {
    let (temp, _) = calendar_task_fixture();
    let tasks = temp.path().join("tasks.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    let row = |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.day_cursor());

    // L enters the list on its first row; Down walks tasks, then events; Up stops at 0.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("l", cx);
    })
    .expect("enter the Day panel");
    assert_eq!(row(cx), Some(0));
    cx.update_window(handle, |_, window, cx| {
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("up", cx);
    })
    .expect("walk the rows");
    // Two tasks, two events: rows 0..=3, clamped at the last.
    assert_eq!(row(cx), Some(2));

    // Back to the first row, Space toggles the task there without leaving the calendar.
    cx.update_window(handle, |_, window, cx| {
        window.press("up", cx);
        window.press("up", cx);
        window.press("space", cx);
    })
    .expect("toggle the first task");
    cx.run_until_parked();
    assert!(
        fs::read_to_string(&tasks)
            .expect("tasks")
            .contains("- [x] today task"),
        "Space toggled the source note"
    );

    // Escape from the list returns to the grid first instead of closing the calendar.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
    })
    .expect("leave the list");
    assert_eq!(row(cx), None);
    assert!(
        cx.update(|cx| shell.read(cx).view_active()),
        "still on the calendar"
    );
}

#[gpui_kit::test]
fn utc_events_show_local_and_location_and_notes_round_trip(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let utc = jiff::civil::date(2026, 12, 14)
        .at(15, 0, 0, 0)
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .expect("utc");
    let local = utc.with_time_zone(jiff::tz::TimeZone::system()).datetime();
    write(
        &temp.path().join("calendar/call.ics"),
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//other//EN\r\nBEGIN:VEVENT\r\n\
         UID:call@example.com\r\nDTSTAMP:20261120T120000Z\r\nDTSTART:20261214T150000Z\r\n\
         DTEND:20261214T160000Z\r\nSUMMARY:Call\r\nLOCATION:Room 4\r\nEND:VEVENT\r\n\
         END:VCALENDAR\r\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    // The grid shows the local wall time and the location.
    cx.update(|cx| {
        let CalendarLoad::Loaded(data) = &shell.read(cx).calendar_data else {
            panic!("calendar not loaded");
        };
        let item = data
            .events_on(local.date())
            .next()
            .expect("event on the local day");
        assert_eq!(
            item.time.as_deref(),
            Some(&*local.strftime("%H:%M").to_string())
        );
        assert_eq!(item.location.as_deref(), Some("Room 4"));
    });

    // Untouched, the form keeps the UTC time byte-identical.
    let edit = |window: &mut Window, cx: &mut App| {
        shell.update(cx, |shell, cx| {
            shell.edit_calendar_event("call.ics", "call@example.com".into(), window, cx);
        });
        window.render_frame(cx);
    };
    cx.update_window(handle, |_, window, cx| {
        edit(window, cx);
        shell.update(cx, |shell, cx| {
            let editor = shell.calendar_editor.as_ref().expect("editor");
            assert_eq!(
                editor.time.read(cx).value(),
                local.strftime("%H:%M").to_string()
            );
            assert_eq!(editor.location.read(cx).value(), "Room 4");
        });
        window.click("calendar-editor-save", cx);
    })
    .expect("saved untouched");
    cx.run_until_parked();
    let text = fs::read_to_string(temp.path().join("calendar/call.ics")).expect("text");
    assert!(text.contains("DTSTART:20261214T150000Z"), "{text}");
    assert!(text.contains("DTEND:20261214T160000Z"), "{text}");

    // Notes are written; an empty Location clears it.
    cx.update_window(handle, |_, window, cx| {
        edit(window, cx);
        shell.update(cx, |shell, cx| {
            let editor = shell.calendar_editor.as_ref().expect("editor");
            editor
                .location
                .update(cx, |state, cx| state.set_value("", window, cx));
            editor.notes.update(cx, |state, cx| {
                state.set_value("Agenda:\nbudget", window, cx);
            });
        });
        window.click("calendar-editor-save", cx);
    })
    .expect("saved notes");
    cx.run_until_parked();
    let text = fs::read_to_string(temp.path().join("calendar/call.ics")).expect("text");
    assert!(!text.contains("LOCATION"), "{text}");
    assert!(text.contains("DESCRIPTION:Agenda:\\nbudget"), "{text}");
    assert!(text.contains("DTSTART:20261214T150000Z"), "{text}");
}

#[gpui_kit::test]
fn deleting_a_series_asks_first(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("calendar/weekly.ics"),
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
         BEGIN:VEVENT\r\nUID:series\r\nDTSTAMP:20260101T000000Z\r\n\
         DTSTART:20261125T100000\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Series\r\nEND:VEVENT\r\n\
         END:VCALENDAR\r\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    let ask = |window: &mut Window, cx: &mut App| {
        shell.update(cx, |shell, cx| {
            shell.open_delete_series_prompt("weekly.ics", "series", window, cx);
        });
        window.render_frame(cx);
    };

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        ask(window, cx);
        assert!(window.try_find("delete-series-prompt").is_some());
        window.click("delete-series-cancel", cx);
    })
    .expect("cancel");
    cx.run_until_parked();
    assert!(temp.path().join("calendar/weekly.ics").exists());

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        ask(window, cx);
        window.click("delete-series-confirm", cx);
    })
    .expect("confirm");
    cx.run_until_parked();
    assert!(!temp.path().join("calendar/weekly.ics").exists());
    assert!(temp.path().join(".trash/weekly.ics").exists());
}

#[gpui_kit::test]
fn the_form_deletes_a_series_only_after_asking(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("calendar/weekly.ics"),
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
         BEGIN:VEVENT\r\nUID:series\r\nDTSTAMP:20260101T000000Z\r\n\
         DTSTART:20261125T100000\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Series\r\nEND:VEVENT\r\n\
         END:VCALENDAR\r\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.edit_calendar_event("weekly.ics", "series".to_owned(), window, cx);
        });
        window.render_frame(cx);
        window.click("calendar-editor-delete", cx);
        window.render_frame(cx);
        assert!(window.try_find("delete-series-prompt").is_some());
    })
    .expect("asks");
    cx.run_until_parked();
    assert!(temp.path().join("calendar/weekly.ics").exists());

    cx.update_window(handle, |_, window, cx| {
        window.click("delete-series-confirm", cx);
    })
    .expect("confirm");
    cx.run_until_parked();
    assert!(temp.path().join(".trash/weekly.ics").exists());
    cx.update(|cx| assert!(shell.read(cx).calendar_editor.is_none()));
}

#[gpui_kit::test]
fn an_untouched_end_keeps_the_event_length(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let event = |uid: &str, start: &str, end: &str| {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:{start}\r\nDTEND:{end}\r\nSUMMARY:{uid}\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n"
        )
    };
    write(
        &temp.path().join("calendar/hour.ics"),
        &event("hour", "20261214T090000", "20261214T100000"),
    );
    write(
        &temp.path().join("calendar/day.ics"),
        &event("day", "20261214T090000", "20261215T090000"),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);

    // Moving the start past an untouched end keeps the hour, not a 23-hour event.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.edit_calendar_event("hour.ics", "hour".to_owned(), window, cx);
            let editor = shell.calendar_editor.as_ref().expect("editor");
            editor
                .time
                .update(cx, |state, cx| state.set_value("11:00", window, cx));
        });
        window.render_frame(cx);
        window.click("calendar-editor-save", cx);
    })
    .expect("moved start");
    cx.run_until_parked();
    let text = fs::read_to_string(temp.path().join("calendar/hour.ics")).expect("text");
    assert!(text.contains("DTSTART:20261214T110000"), "{text}");
    assert!(text.contains("DTEND:20261214T120000"), "{text}");

    // A 24-hour event shows End equal to its start and still saves as it was.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.edit_calendar_event("day.ics", "day".to_owned(), window, cx);
            let editor = shell.calendar_editor.as_ref().expect("editor");
            editor
                .title
                .update(cx, |state, cx| state.set_value("Whole day", window, cx));
        });
        window.render_frame(cx);
        window.click("calendar-editor-save", cx);
    })
    .expect("saved 24h");
    cx.run_until_parked();
    let text = fs::read_to_string(temp.path().join("calendar/day.ics")).expect("text");
    assert!(text.contains("SUMMARY:Whole day"), "{text}");
    assert!(text.contains("DTEND:20261215T090000"), "{text}");
}
