use super::*;

fn registry_paths(vault: &Path) -> Vec<String> {
    app_projects::Registry::load(vault)
        .expect("registry")
        .projects
        .into_iter()
        .map(|entry| entry.path)
        .collect()
}

/// `git status --porcelain` of `repo`: empty when ksic left it alone.
fn dirty(repo: &Path) -> String {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["status", "--porcelain"])
        .output()
        .expect("git status");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[gpui_kit::test]
fn the_list_shows_registered_and_detected_projects_newest_first(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-projects").selected(), Some(true));
        assert!(window.try_find("projects-view").is_some());
        let sic = window
            .find("project-0")
            .label()
            .expect("first row")
            .to_owned();
        assert!(sic.starts_with("Sic - 1 open - next 1 Dec"), "{sic:?}");
        assert!(sic.ends_with("repository"), "{sic:?}");
        let repo = window
            .find("project-1")
            .label()
            .expect("second row")
            .to_owned();
        assert!(repo.starts_with("repo - "), "{repo:?}");
        assert!(
            !repo.contains("open"),
            "a repository has no task count: {repo:?}"
        );
        assert!(repo.ends_with("repository"), "{repo:?}");
        assert_eq!(window.find("project-2").label(), Some("Gone - missing"));
        let status = window.find("status-vault");
        let status = status.label().expect("status");
        assert!(status.contains("3 projects"), "{status:?}");
        assert!(
            window.try_find("note-0").is_some(),
            "the sidebar stays the notes tree"
        );
    })
    .expect("the list");
}

#[gpui_kit::test]
fn search_narrows_the_list_and_enter_opens_a_hub(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("/", cx);
        window.input("gon", cx);
        window.render_frame(cx);
        assert_eq!(window.find("project-0").label(), Some("Gone - missing"));
        assert!(window.try_find("project-1").is_none());
        window.input("zzz", cx);
        window.render_frame(cx);
        assert!(window.try_find("project-0").is_none());
        assert_eq!(
            window.find("projects-no-match").label(),
            Some("No project matches")
        );
    })
    .expect("search");
    assert!(cx.update(|cx| shell.read(cx).project_tab().is_none()));
}

#[gpui_kit::test]
fn an_empty_list_offers_new_project_and_use_folder(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("projects-empty").is_some());
        assert!(window.try_find("project-new").is_some());
        assert!(window.try_find("project-use-folder").is_some());
        window.click("project-use-folder", cx);
        window.render_frame(cx);
    })
    .expect("use folder prompt");
    assert_eq!(
        cx.update(|cx| shell.read(cx).palette.as_ref().map(|p| p.mode)),
        Some(PaletteMode::UseFolder)
    );
}

#[gpui_kit::test]
fn a_hub_is_one_tab_with_its_sections(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            shell
                .read(cx)
                .tabs
                .iter()
                .filter(|tab| matches!(tab, Tab::Project(_)))
                .count(),
            1,
            "one hub tab per project"
        );
        assert_eq!(window.find("project-title").label(), Some("Sic"));
        assert_eq!(window.find("project-path").label(), Some("Projects/Sic"));
        assert_eq!(
            window.find("project-description").label(),
            Some("Compiler work")
        );
        assert!(
            window.try_find("project-readme").is_some(),
            "README.md renders"
        );
        assert_eq!(
            window.find("project-progress").label(),
            Some("2 of 3 tasks closed - next: model task (1 Dec)")
        );
        assert_eq!(
            window.find("project-tasks-heading").label(),
            Some("Tasks - 1 open")
        );
        assert_eq!(
            window.find("task-0").label(),
            Some("[ ] model task - Sic - alpha - 1 Dec")
        );
        assert!(
            window.try_find("task-1").is_none(),
            "closed tasks are not rows"
        );
        assert_eq!(
            window.find("project-recent-0").label(),
            Some("alpha"),
            "the note edited last comes first"
        );
        assert_eq!(window.find("project-recent-1").label(), Some("parser"));
        assert_eq!(
            window.find("project-repository-heading").label(),
            Some("Repository")
        );
        assert_eq!(window.find("project-repo-path").label(), Some("repo"));
        let status = window.find("status-vault");
        let status = status.label().expect("status");
        assert!(status.contains("1 open task"), "{status:?}");
        assert_eq!(
            window.find("tab-projects").selected(),
            Some(true),
            "a hub lights the Projects rail cell"
        );
    })
    .expect("the hub");

    cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
    })
    .expect("open the task note");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("Projects/Sic/alpha.md".to_owned())
    );
}

#[test]
fn repo_summary_names_branch_changes_and_drift() {
    let mut snapshot = app_git::RepoSnapshot {
        branch: Some("main".to_owned()),
        head: None,
        staged: 1,
        unstaged: 1,
        untracked: 1,
        conflicted: 0,
        ahead: 2,
        behind: 0,
        commits: Vec::new(),
    };
    assert_eq!(
        super::super::projects::repo_summary(&snapshot),
        "main - 3 changed - 2 ahead"
    );
    snapshot.staged = 0;
    snapshot.unstaged = 0;
    snapshot.untracked = 0;
    snapshot.ahead = 0;
    snapshot.behind = 1;
    snapshot.branch = None;
    assert_eq!(
        super::super::projects::repo_summary(&snapshot),
        "detached - clean - 1 behind"
    );
}

#[gpui_kit::test]
fn a_hub_loads_repository_state_in_the_background(cx: &mut TestAppContext) {
    let temp = project_fixture();
    write(&temp.path().join("repo/dirty.txt"), "x\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("project-repo-state").label(),
            Some("main - 1 changed")
        );
        assert_eq!(
            window
                .find("project-repo-commit-0")
                .label()
                .map(|l| l.ends_with(" initial")),
            Some(true)
        );
        assert!(window.try_find("project-repo-commit-1").is_none());
    })
    .expect("repository state");
    assert_eq!(
        dirty(&temp.path().join("repo")),
        "?? dirty.txt\n",
        "read-only"
    );
}

#[gpui_kit::test]
fn a_broken_repository_path_shows_an_error_and_keeps_open(cx: &mut TestAppContext) {
    let temp = project_fixture();
    write_registry(
        temp.path(),
        r#"{ "projects": [ { "path": "Projects/Sic", "repo": "nowhere" } ] }"#,
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let error = window.find("project-repo-state");
        assert!(
            error.label().is_some_and(|l| l.contains("nowhere")),
            "{:?}",
            error.label()
        );
        assert_eq!(window.find("project-repo-path").label(), Some("nowhere"));
        assert!(window.try_find("project-open-repo").is_some());
    })
    .expect("error state");
}

#[gpui_kit::test]
fn a_project_without_a_repository_has_no_repository_state(cx: &mut TestAppContext) {
    let temp = project_fixture();
    write_registry(
        temp.path(),
        r#"{ "projects": [ { "path": "Projects/Sic" } ] }"#,
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-repo-state").is_none());
    })
    .expect("no repository");
}

#[gpui_kit::test]
fn a_repository_hub_hides_tasks_and_progress(cx: &mut TestAppContext) {
    let temp = project_fixture();
    write(&temp.path().join("repo/todo.md"), "- [ ] inside the repo\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "repo", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("project-title").label(), Some("repo"));
        assert!(window.try_find("project-tasks-heading").is_none());
        assert!(window.try_find("project-progress").is_none());
        assert!(window.try_find("task-0").is_none());
        assert_eq!(window.find("project-repo-path").label(), Some("repo"));
        assert!(window.try_find("project-open-repo").is_some());
        assert!(
            window.try_find("project-link-repo").is_none(),
            "a repository is its own repo"
        );
        let status = window.find("status-vault");
        assert_eq!(status.label(), Some("Repository"));
    })
    .expect("the repository hub");
    assert!(
        cx.update(|cx| shell.read(cx).project_task_indices().is_empty()),
        "keys find no hub task"
    );
}

#[gpui_kit::test]
fn the_note_walk_still_descends_into_a_repository(cx: &mut TestAppContext) {
    let temp = project_fixture();
    write(
        &temp.path().join("repo/docs/design.md"),
        "# Design\nneedle\n",
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("folder-repo").is_some());
        assert!(
            shell
                .read(cx)
                .vault
                .as_ref()
                .expect("vault")
                .notes
                .contains(&"repo/docs/design.md".to_owned()),
            "the repository's notes stay in the vault"
        );
    })
    .expect("tree");
    open_hub(handle, &shell, "repo", cx);
    let notes = cx.update(|cx| {
        shell
            .read(cx)
            .open_project_ref()
            .map(|project| project.notes.clone())
            .unwrap_or_default()
    });
    assert!(
        notes.contains(&"repo/docs/design.md".to_owned()),
        "{notes:?}"
    );
}

#[gpui_kit::test]
fn hub_new_task_writes_the_projects_tasks_note_and_nothing_else(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.click("project-new-task", cx);
        window.render_frame(cx);
        window.input("write the lexer", cx);
        window.press("enter", cx);
    })
    .expect("capture from the hub");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Projects/Sic/Tasks.md")).expect("tasks note"),
        "- [ ] write the lexer\n"
    );
    assert!(!temp.path().join("Projects/Sic/Inbox.md").exists());
    assert!(!temp.path().join("Inbox.md").exists());
    assert!(
        !temp.path().join("Projects/Sic/_project.md").exists(),
        "no marker is ever written"
    );
}

#[gpui_kit::test]
fn a_timed_capture_on_a_hub_makes_an_event_linked_to_its_folder(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.click("project-new-task", cx);
        window.render_frame(cx);
        window.input("Demo fri 10:00-11:00", cx);
        window.press("enter", cx);
    })
    .expect("capture from the hub");
    cx.run_until_parked();

    let ics = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar dir")
        .map(|entry| fs::read_to_string(entry.expect("entry").path()).expect("ics"))
        .next()
        .expect("one event");
    assert!(ics.contains("X-SIC-LINK:Projects/Sic"), "{ics}");
    assert!(!temp.path().join("Projects/Sic/Tasks.md").exists());
}

#[gpui_kit::test]
fn a_repository_hub_captures_into_the_inbox_and_stays_clean(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    assert_eq!(dirty(&temp.path().join("repo")), "");
    open_hub(handle, &shell, "repo", cx);

    cx.update_window(handle, |_, window, cx| {
        window.click("project-new-task", cx);
        window.render_frame(cx);
        let palette = shell.read(cx).palette.as_ref().expect("capture prompt");
        assert_eq!(palette.target.as_deref(), Some("Inbox.md"));
        let hint = palette.hint.clone().expect("the prompt says why");
        assert!(hint.contains("repo is a repository"), "{hint:?}");
        window.input("not in the repo", cx);
        window.press("enter", cx);
    })
    .expect("capture from the repository hub");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Inbox.md")).expect("inbox"),
        "- [ ] not in the repo\n"
    );
    assert!(!temp.path().join("repo/Tasks.md").exists());
    assert_eq!(
        dirty(&temp.path().join("repo")),
        "",
        "git status stays clean"
    );
}

#[gpui_kit::test]
fn new_project_registers_the_folder_and_writes_no_marker(cx: &mut TestAppContext) {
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

    assert!(temp.path().join("Projects/Atlas").is_dir());
    assert_eq!(
        fs::read_dir(temp.path().join("Projects/Atlas"))
            .expect("folder")
            .count(),
        0,
        "nothing is written inside the project"
    );
    assert_eq!(registry_paths(temp.path()), ["Projects/Atlas"]);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).project_tab().as_deref(),
            Some("Projects/Atlas")
        );
        assert_eq!(window.find("project-title").label(), Some("Atlas"));
        assert_eq!(
            window.find("project-description").label(),
            Some("Add a short description")
        );
    })
    .expect("hub opens");
}

#[gpui_kit::test]
fn a_timetable_line_in_new_project_makes_a_course_with_a_linked_weekly_event(
    cx: &mut TestAppContext,
) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_entry_prompt(PaletteMode::NewProject, None, None, window, cx);
        });
        window.render_frame(cx);
        window.input("Algorithms mon,wed 10:00-11:30 until 2099-05-30", cx);
        window.press("enter", cx);
    })
    .expect("create a course");
    cx.run_until_parked();

    assert!(temp.path().join("Projects/Algorithms").is_dir());
    assert_eq!(registry_paths(temp.path()), ["Projects/Algorithms"]);
    let events: Vec<_> = fs::read_dir(temp.path().join("calendar"))
        .expect("calendar")
        .map(|entry| fs::read_to_string(entry.expect("entry").path()).expect("ics"))
        .collect();
    assert_eq!(events.len(), 1);
    for part in [
        "SUMMARY:Algorithms",
        "X-SIC-LINK:Projects/Algorithms",
        "BYDAY=MO,WE",
        "UNTIL=20990530T235959",
    ] {
        assert!(events[0].contains(part), "{part} in {}", events[0]);
    }
}

#[gpui_kit::test]
fn use_folder_as_project_registers_in_place_and_refuses_a_project(cx: &mut TestAppContext) {
    let temp = project_fixture();
    fs::create_dir_all(temp.path().join("Notes")).expect("folder");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    assert!(cx.update(|cx| shell.read(cx).can_use_as_project("Notes")));
    assert!(!cx.update(|cx| shell.read(cx).can_use_as_project("Projects/Sic")));
    assert!(!cx.update(|cx| shell.read(cx).can_use_as_project("repo")));

    for (folder, expect_open) in [("Notes", true), ("repo", false), ("Projects/Sic", false)] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            shell.update(cx, |shell, cx| {
                shell.open_entry_prompt(PaletteMode::UseFolder, None, None, window, cx);
            });
            window.render_frame(cx);
            window.input(folder, cx);
            window.press("enter", cx);
        })
        .expect("use folder");
        cx.run_until_parked();
        let opened = cx.update(|cx| shell.read(cx).project_tab().as_deref() == Some(folder));
        assert_eq!(opened, expect_open, "{folder}");
        if !expect_open {
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                shell.update(cx, |shell, cx| shell.close_palette(window, cx));
            })
            .expect("close prompt");
        }
    }
    assert!(registry_paths(temp.path()).contains(&"Notes".to_owned()));
    assert!(
        !temp.path().join("Notes/_project.md").exists(),
        "no marker is written"
    );
}

#[gpui_kit::test]
fn a_marker_note_is_an_ordinary_note(cx: &mut TestAppContext) {
    let temp = typed_project_note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-0").is_none(), "no project");
        assert!(window.try_find("projects-empty").is_some());
    })
    .expect("no projects");
    assert!(
        cx.update(|cx| {
            shell
                .read(cx)
                .vault
                .as_ref()
                .expect("vault")
                .notes
                .contains(&"Projects/Zed/_project.md".to_owned())
        }),
        "the marker note stays in the vault"
    );
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_vault_note("Projects/Zed/_project.md", window, cx);
        });
    })
    .expect("open it");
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
    open_tasks_filtered(handle, &shell, TaskFilter::NoDate, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("task-group-no-project").is_some(),
            "the marker's folder is not a project"
        );
    })
    .expect("tasks");
}

#[gpui_kit::test]
fn renaming_or_moving_a_project_folder_updates_its_entry(cx: &mut TestAppContext) {
    let temp = project_fixture();
    fs::create_dir_all(temp.path().join("Archive")).expect("archive");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.move_entry("Projects/Sic", "Archive", window, cx);
        });
    })
    .expect("move");
    cx.run_until_parked();

    assert_eq!(
        registry_paths(temp.path()),
        ["Archive/Sic", "Projects/Gone"],
        "the entry follows the folder"
    );
    assert_eq!(
        cx.update(|cx| shell.read(cx).project_tab()),
        Some("Archive/Sic".to_owned())
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("project-title").label(), Some("Sic"));
        assert_eq!(window.find("project-path").label(), Some("Archive/Sic"));
        assert_eq!(
            window.find("project-description").label(),
            Some("Compiler work"),
            "the description came along"
        );
    })
    .expect("the hub followed the move");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("Archive/Sic", "Sic2", window, cx);
        });
    })
    .expect("rename");
    cx.run_until_parked();
    assert_eq!(registry_paths(temp.path())[0], "Archive/Sic2");
}

#[gpui_kit::test]
fn a_gone_folder_is_missing_until_the_user_removes_it(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("project-2").label(), Some("Gone - missing"));
    })
    .expect("missing row");
    assert!(
        registry_paths(temp.path()).contains(&"Projects/Gone".to_owned()),
        "loading never prunes"
    );

    open_hub(handle, &shell, "Projects/Gone", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-folder-missing").is_some());
        assert!(window.try_find("project-new-task").is_none());
        window.click("project-remove", cx);
        window.render_frame(cx);
        // Removing asks first; cancelling keeps the entry.
        assert!(window.try_find("remove-project-prompt").is_some());
        window.click("remove-project-cancel", cx);
    })
    .expect("cancel remove");
    cx.run_until_parked();
    assert!(registry_paths(temp.path()).contains(&"Projects/Gone".to_owned()));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("project-remove", cx);
        window.render_frame(cx);
        window.click("remove-project-confirm", cx);
    })
    .expect("remove");
    cx.run_until_parked();

    assert_eq!(registry_paths(temp.path()), ["Projects/Sic"]);
    assert_eq!(cx.update(|cx| shell.read(cx).project_tab()), None);
}

#[gpui_kit::test]
fn trashing_a_project_folder_keeps_its_entry_as_missing(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.trash_entry("Projects/Sic", window, cx)
        });
    })
    .expect("trash");
    cx.run_until_parked();

    assert!(registry_paths(temp.path()).contains(&"Projects/Sic".to_owned()));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("project-folder-missing").is_some());
    })
    .expect("hub shows missing");
}

#[gpui_kit::test]
fn remove_project_deletes_only_the_entry(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    // The hub offers Remove only for a missing folder; this is the row menu's path.
    cx.update_window(handle, |_, window, cx| {
        assert!(window.try_find("project-remove").is_none());
        shell.update(cx, |shell, cx| {
            shell.remove_project("Projects/Sic", window, cx)
        });
    })
    .expect("remove");
    cx.run_until_parked();

    assert!(!registry_paths(temp.path()).contains(&"Projects/Sic".to_owned()));
    assert!(temp.path().join("Projects/Sic/alpha.md").is_file());
    assert_eq!(cx.update(|cx| shell.read(cx).project_tab()), None);
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(
            shell
                .nearest_project_folder("Projects/Sic/alpha.md")
                .is_none()
        );
    });
}

#[gpui_kit::test]
fn removing_a_repository_project_hides_it_and_keeps_the_folder(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "repo", cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.remove_project("repo", window, cx));
    })
    .expect("remove");
    cx.run_until_parked();

    assert!(temp.path().join("repo/.git").exists());
    assert_eq!(dirty(&temp.path().join("repo")), "");
    open_project_pane(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let labels: Vec<String> = (0..3)
            .filter_map(|n| window.try_find(format!("project-{n}")))
            .filter_map(|row| row.label().map(str::to_owned))
            .collect();
        assert!(
            !labels.iter().any(|label| label.starts_with("repo")),
            "{labels:?}"
        );
    })
    .expect("list");
}

#[gpui_kit::test]
fn an_unreadable_registry_warns_keeps_repositories_and_is_never_overwritten(
    cx: &mut TestAppContext,
) {
    let temp = project_fixture();
    write_registry(temp.path(), "{ projects: [oops");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let warning = window
            .find("projects-warning")
            .label()
            .expect("warning")
            .to_owned();
        assert!(warning.contains("projects.json"), "{warning:?}");
        assert!(
            window
                .find("project-0")
                .label()
                .is_some_and(|l| l.starts_with("repo"))
        );
    })
    .expect("list");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_project_description("repo", "text", window, cx);
        });
    })
    .expect("describe");
    assert_eq!(
        fs::read_to_string(temp.path().join(".ksic/projects.json")).expect("registry"),
        "{ projects: [oops"
    );
}

#[gpui_kit::test]
fn the_description_is_edited_through_the_prompt_and_saved_to_the_registry(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "repo", cx);

    cx.update_window(handle, |_, window, cx| {
        assert_eq!(
            window.find("project-description").label(),
            Some("Add a short description")
        );
        window.click("project-description", cx);
        window.render_frame(cx);
        window.input("Scratch repo", cx);
        window.press("enter", cx);
    })
    .expect("edit");
    cx.run_until_parked();

    let registry = app_projects::Registry::load(temp.path()).expect("registry");
    let entry = registry
        .projects
        .iter()
        .find(|entry| entry.path == "repo")
        .expect("repo entry");
    assert_eq!(entry.description.as_deref(), Some("Scratch repo"));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("project-description").label(),
            Some("Scratch repo")
        );
    })
    .expect("shown");
    assert_eq!(
        dirty(&temp.path().join("repo")),
        "",
        "nothing is written in the repo"
    );
}

#[gpui_kit::test]
fn the_link_picker_and_lookup_read_the_registry(cx: &mut TestAppContext) {
    let temp = project_fixture();
    write(
        &temp.path().join("Elsewhere/_project.md"),
        "# Not a project\n",
    );
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        let folders = shell.project_folders();
        assert!(folders.contains(&"Projects/Sic".to_owned()), "{folders:?}");
        assert!(folders.contains(&"repo".to_owned()), "{folders:?}");
        assert!(!folders.contains(&"Elsewhere".to_owned()), "{folders:?}");
        assert_eq!(
            shell.nearest_project_folder("Projects/Sic/notes/parser.md"),
            Some("Projects/Sic".to_owned())
        );
        assert_eq!(shell.nearest_project_folder("plain.md"), None);
        let choices = shell.link_choices(None);
        let projects = choices.first().expect("project group");
        assert_eq!(
            projects.items.len(),
            3,
            "registry entries plus the repository"
        );
    });
}

#[gpui_kit::test]
fn project_folders_carry_a_tree_marker_and_open_from_the_menu(cx: &mut TestAppContext) {
    let temp = project_fixture();
    fs::create_dir_all(temp.path().join("Projects/Gone")).expect("gone folder");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("folder-Projects/Sic").label(),
            Some("Sic, project folder, repository")
        );
        assert_eq!(
            window.find("folder-repo").label(),
            Some("repo, project folder, repository")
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
        assert!(
            !rows.contains(&"Use folder as project".to_owned()),
            "{rows:?}"
        );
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
        assert_eq!(window.find("project-title").label(), Some("Sic"));
        assert!(shell.read(cx).view_active());
    })
    .expect("hub from the tree");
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
    }
    write(&temp.path().join("Plain/a.md"), "# Plain\n");
    write_registry(temp.path(), r#"{ "projects": [ { "path": "Plain" } ] }"#);
    let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for (path, label) in [
            ("repos/Hub", "Hub, project folder, GitHub repository"),
            ("repos/Lab", "Lab, project folder, GitLab repository"),
            ("repos/Forge", "Forge, project folder, repository"),
            ("Plain", "Plain, project folder, no repository"),
        ] {
            assert_eq!(
                window.find(format!("folder-{path}")).label(),
                Some(label),
                "{path}"
            );
        }
    })
    .expect("frame");
}

#[gpui_kit::test]
fn the_hub_lists_linked_events_and_prefills_new_event(cx: &mut TestAppContext) {
    let temp = project_event_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let first = window
            .find("project-event-0")
            .label()
            .expect("first")
            .to_owned();
        assert!(first.contains("Lecture"), "{first:?}");
        assert_eq!(
            window.find("project-events-heading").label(),
            Some("Events")
        );
        assert!(window.try_find("project-link-repo").is_some());
        let second = window
            .find("project-event-1")
            .label()
            .expect("second")
            .to_owned();
        assert!(second.contains("Project day"), "{second:?}");
        assert!(
            window.try_find("project-event-2").is_none(),
            "the other project and the past event are excluded"
        );
    })
    .expect("events");

    cx.update_window(handle, |_, window, cx| {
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
    })
    .expect("prefilled link");
}

#[gpui_kit::test]
fn the_rail_opens_the_list_and_the_sidebar_pane_is_gone(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-projects", cx);
        window.render_frame(cx);
    })
    .expect("rail");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("projects-view").is_some());
        assert!(shell.read(cx).projects_selected());
        assert!(window.try_find("project-list").is_some());
        window.press("escape", cx);
    })
    .expect("escape");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            !shell.read(cx).projects_selected(),
            "Escape closes the list"
        );
    })
    .expect("notes");
}

#[gpui_kit::test]
fn the_hub_header_keeps_every_action_at_the_minimum_window(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Sic", cx);

    cx.update_window(handle, |_, window, cx| {
        window.resize(size(px(640.), px(480.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        let header = window.find("project-header").bounds();
        for action in [
            "project-back",
            "project-new-note",
            "project-new-task",
            "project-new-event",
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
fn a_hub_tab_is_titled_by_its_project_and_restores_by_folder(cx: &mut TestAppContext) {
    let temp = project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // Before the list loads the title is the folder name; after, the project's.
    cx.update(|cx| shell.update(cx, |shell, _| shell.set_project_tab("Projects/Sic")));
    assert_eq!(
        cx.update(|cx| shell.read(cx).project_tab_title_for_test())
            .as_deref(),
        Some("Sic")
    );
    open_hub(handle, &shell, "Projects/Sic", cx);
    let entry = cx.update(|cx| {
        shell
            .read(cx)
            .tabs
            .iter()
            .filter_map(Tab::entry)
            .find(|entry| matches!(entry, TabEntry::View(ViewEntry::Project { .. })))
    });
    assert_eq!(
        entry,
        Some(TabEntry::View(ViewEntry::Project {
            folder: "Projects/Sic".to_owned()
        }))
    );
}

#[gpui_kit::test]
fn hub_tasks_toggle_and_a_stale_task_index_opens_nothing(cx: &mut TestAppContext) {
    let temp = split_project_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Projects/Zed", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("task-1").label(),
            Some("[ ] zed task - Zed - zed")
        );
        window.press("space", cx);
    })
    .expect("toggle");
    cx.run_until_parked();
    assert!(
        fs::read_to_string(temp.path().join("Projects/Zed/zed.md"))
            .expect("zed")
            .contains("- [x] zed task")
    );
    assert!(
        fs::read_to_string(temp.path().join("Projects/Sic/sic.md"))
            .expect("sic")
            .contains("- [ ] model task"),
        "another project's task is untouched"
    );
}

#[gpui_kit::test]
fn link_repository_lists_the_repos_root_and_links_the_chosen_one(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write_registry(temp.path(), r#"{ "projects": [ { "path": "Course" } ] }"#);
    write(&temp.path().join("Course/notes.md"), "# Notes\n");
    let code = tempfile::tempdir().expect("repos root");
    init_repo(&code.path().join("algo"));
    init_repo(&code.path().join("os"));
    fs::create_dir_all(code.path().join("plain")).expect("plain folder");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_hub(handle, &shell, "Course", cx);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.repos_root = Some(code.path().to_path_buf());
            shell.link_repository(window, cx);
        });
        let palette = shell.read(cx).palette.as_ref().expect("repo palette");
        assert_eq!(palette.mode, PaletteMode::Repos);
        // Two repositories (plain has no .git), then the native picker's row.
        assert_eq!(palette.ranked.len(), 3);
        assert_eq!(palette.ranked[2], OTHER_REPOSITORY);
        shell.update(cx, |shell, cx| {
            shell.confirm_palette(IndexPath::default().row(1), window, cx)
        });
    })
    .expect("choose the second repository");
    cx.run_until_parked();

    let registry = fs::read_to_string(temp.path().join(".ksic/projects.json")).expect("registry");
    assert!(
        registry.contains(&code.path().join("os").to_string_lossy().into_owned()),
        "{registry}"
    );
    assert!(shell.read_with(cx, |shell, _| shell.palette.is_none()));
}

#[gpui_kit::test]
fn nested_projects_count_a_task_once_and_dates_agree(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    let today = jiff::ZonedDateTime::now().date();
    let next_year = today.checked_add(jiff::Span::new().years(1)).expect("year");
    write(
        &temp.path().join(".ksic/projects.json"),
        r#"{"projects": [{"path": "Uni"}, {"path": "Uni/CS101"}]}"#,
    );
    write(&temp.path().join("Uni/plan.md"), "# Plan\n");
    write(
        &temp.path().join("Uni/CS101/hw.md"),
        &format!("- [ ] HW1 ⏳ {today}\n- [ ] Exam 📅 {next_year}\n"),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_project_pane(handle, cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        let ProjectState::Loaded(projects) = &shell.projects else {
            panic!("projects not loaded");
        };
        let slot = |folder: &str| {
            (0..2)
                .find(|slot| projects.get(*slot).is_some_and(|p| p.folder == folder))
                .expect("slot")
        };
        // The nested project owns its tasks; the outer one does not count them too.
        assert_eq!(projects.open_tasks(slot("Uni"), &shell.tasks).0, 0);
        let (open, next) = projects.open_tasks(slot("Uni/CS101"), &shell.tasks);
        assert_eq!(open, 2);
        // A scheduled date is the task's day everywhere, here the project's "next".
        assert_eq!(next, Some(today.to_string()));

        // A date in another year carries the year.
        let today_text = today.to_string();
        assert!(
            dated_short_date(&next_year.to_string(), &today_text)
                .ends_with(&next_year.year().to_string())
        );
        assert!(!dated_short_date(&today_text, &today_text).ends_with(&today.year().to_string()));
    });
}
