use super::*;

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
