//! The `Tab` enum's identity, order and persistence rules (D-0045).

use super::*;

/// What each tab in the strip is, in order: `note:<path>`, `calendar`, `garden` or
/// `project:<marker>`.
fn strip(shell: &Shell) -> Vec<String> {
    shell
        .tabs
        .iter()
        .map(|tab| match tab {
            Tab::Note(note) => format!("note:{}", note.path),
            Tab::Calendar(_) => "calendar".to_owned(),
            Tab::Garden(_) => "garden".to_owned(),
            Tab::Tasks(_) => "tasks".to_owned(),
            Tab::Project(page) => format!("project:{}", page.marker),
        })
        .collect()
}

/// The strip entry of the selected tab.
fn selected(shell: &Shell) -> Option<String> {
    shell.selected.map(|index| strip(shell)[index].clone())
}

fn two_project_vault() -> TempDir {
    let temp = fixture_vault();
    write(&temp.path().join("Uni/A/_project.md"), "# A\n");
    write(&temp.path().join("Uni/A/notes.md"), "- [ ] a task\n");
    write(&temp.path().join("Uni/B/_project.md"), "# B\n");
    temp
}

#[gpui_kit::test]
fn opening_a_view_again_selects_its_tab_instead_of_adding_one(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.show_garden(window, cx);
            // Back to a note, then to each view again.
            shell.activate_tab(0, window, cx);
            shell.show_calendar(window, cx);
            shell.show_garden(window, cx);
            shell.show_calendar(window, cx);
        });
    })
    .expect("reopen the views");
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(
            strip(shell),
            ["note:alpha.md", "calendar", "garden"],
            "one tab per view, in the order they first opened"
        );
        assert_eq!(selected(shell).as_deref(), Some("calendar"));
    });
}

#[gpui_kit::test]
fn a_project_page_is_one_tab_per_folder(cx: &mut TestAppContext) {
    let temp = two_project_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_project_folder("Uni/A", window, cx);
            shell.open_project_folder("Uni/B", window, cx);
            shell.open_project_folder("Uni/A", window, cx);
        });
    })
    .expect("open the project pages");
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        let pages: Vec<_> = strip(shell)
            .into_iter()
            .filter(|tab| tab.starts_with("project:"))
            .collect();
        assert_eq!(
            pages,
            ["project:Uni/A/_project.md", "project:Uni/B/_project.md"]
        );
        assert_eq!(
            selected(shell).as_deref(),
            Some("project:Uni/A/_project.md")
        );
        assert_eq!(shell.project_tab().as_deref(), Some("Uni/A/_project.md"));
    });
}

#[gpui_kit::test]
fn closing_the_selected_view_returns_to_the_note_you_are_in(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // Two notes, the second selected, then a calendar and a garden opened over it.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
            shell.show_calendar(window, cx);
            shell.show_garden(window, cx);
        });
    })
    .expect("open views");
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            strip(shell.read(cx)),
            ["note:alpha.md", "note:zeta.md", "calendar", "garden"]
        );
        assert_eq!(selected(shell.read(cx)).as_deref(), Some("garden"));
    });

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            let garden = shell.garden_index().expect("garden tab");
            shell.close_tab(garden, window, cx);
        });
    })
    .expect("close the garden");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(
            selected(shell).as_deref(),
            Some("note:zeta.md"),
            "the note you were in, not the neighbouring calendar"
        );
        assert_eq!(strip(shell), ["note:alpha.md", "note:zeta.md", "calendar"]);
        assert!(!shell.view_active());
        assert!(shell.pane == SidebarPane::Notes);
    });
}

#[gpui_kit::test]
fn ctrl_tab_walks_notes_and_views_in_strip_order(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.show_calendar(window, cx);
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open tabs");
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            strip(shell.read(cx)),
            ["note:alpha.md", "calendar", "note:zeta.md"]
        );
    });

    let mut seen = Vec::new();
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-tab", cx);
        })
        .expect("next tab");
        cx.run_until_parked();
        seen.push(cx.update(|cx| selected(shell.read(cx))));
    }
    assert_eq!(
        seen,
        [
            Some("note:alpha.md".to_owned()),
            Some("calendar".to_owned()),
            Some("note:zeta.md".to_owned())
        ]
    );
}

#[gpui_kit::test]
fn views_and_project_pages_are_saved_in_strip_order(cx: &mut TestAppContext) {
    let temp = two_project_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.show_calendar(window, cx);
            shell.open_project_folder("Uni/A", window, cx);
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
            shell.show_garden(window, cx);
        });
    })
    .expect("open tabs");
    cx.run_until_parked();

    let workspace = Workspace::load(temp.path());
    assert_eq!(
        workspace.tabs,
        [
            // The vault's first note (uppercase sorts before lowercase) opens by default.
            TabEntry::note("Uni/A/_project.md"),
            TabEntry::View(ViewEntry::Calendar),
            TabEntry::View(ViewEntry::Project {
                folder: "Uni/A".to_owned()
            }),
            TabEntry::note("zeta.md"),
            TabEntry::View(ViewEntry::Garden),
        ]
    );
    assert_eq!(workspace.active, Some(TabEntry::View(ViewEntry::Garden)));
}

#[gpui_kit::test]
fn a_saved_strip_restores_views_order_and_selection(cx: &mut TestAppContext) {
    let temp = two_project_vault();
    write(
        &temp.path().join(".ksic/workspace.json"),
        r#"{"tabs":["zeta.md",{"view":"calendar"},{"view":"holograms"},
            {"view":"project","folder":"Uni/A"},"gone.md",{"view":"calendar"},
            {"view":"garden"}],
            "active":{"view":"project","folder":"Uni/A"}}"#,
    );
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(
            strip(shell),
            [
                "note:zeta.md",
                "calendar",
                "project:Uni/A/_project.md",
                "garden"
            ],
            "unknown views, missing notes and repeats are dropped; order kept"
        );
        assert_eq!(
            selected(shell).as_deref(),
            Some("project:Uni/A/_project.md")
        );
        assert!(shell.view_active());
        assert!(shell.pane == SidebarPane::Projects);
        assert_eq!(
            shell.active_note_path().as_deref(),
            Some("zeta.md"),
            "the note you are in is the last note before the selected view"
        );
        assert!(
            matches!(shell.projects, ProjectState::Loaded(_)),
            "the restored page loaded its project"
        );
    });
}

#[gpui_kit::test]
fn a_restored_calendar_reads_its_events(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    write(
        &temp.path().join(".ksic/workspace.json"),
        r#"{"tabs":["alpha.md",{"view":"calendar"}],"active":{"view":"calendar"}}"#,
    );
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.calendar_selected());
        assert!(shell.pane == SidebarPane::Calendar);
        assert!(
            !matches!(shell.calendar_data, CalendarLoad::Loading),
            "the restored calendar finished loading"
        );
    });
}

#[gpui_kit::test]
fn an_older_note_only_workspace_still_restores(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    write(
        &temp.path().join(".ksic/workspace.json"),
        r#"{"tabs":["folder/beta.md","alpha.md"],"active":"alpha.md"}"#,
    );
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(strip(shell), ["note:folder/beta.md", "note:alpha.md"]);
        assert_eq!(selected(shell).as_deref(), Some("note:alpha.md"));
    });
}

#[gpui_kit::test]
fn without_a_saved_strip_the_first_note_opens(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(strip(shell), ["note:alpha.md"]);
        assert_eq!(selected(shell).as_deref(), Some("note:alpha.md"));
    });
}

#[gpui_kit::test]
fn renaming_a_project_folder_moves_its_page_tab(cx: &mut TestAppContext) {
    let temp = two_project_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_project_folder("Uni/A", window, cx);
            shell.open_project_folder("Uni/B", window, cx);
        });
    })
    .expect("open pages");
    cx.run_until_parked();

    cx.update(|cx| {
        shell.update(cx, |shell, _| shell.remap_entry_paths("Uni/A", "Uni/Alpha"));
    });
    cx.update(|cx| {
        let shell = shell.read(cx);
        let pages: Vec<_> = strip(shell)
            .into_iter()
            .filter(|tab| tab.starts_with("project:"))
            .collect();
        assert_eq!(
            pages,
            ["project:Uni/Alpha/_project.md", "project:Uni/B/_project.md"]
        );
    });
}

#[gpui_kit::test]
fn tasks_is_one_tab_from_the_rail_the_palette_and_the_keys(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The sidebar lists notes only; Tasks has no pane of its own.
        assert!(window.try_find("task-pane").is_none());
        window.click("tab-tasks", cx);
        window.render_frame(cx);
        assert_eq!(selected(shell.read(cx)).as_deref(), Some("tasks"));
        assert!(window.try_find("tasks-view").is_some());
        assert!(
            window.try_find("note-0").is_some(),
            "the sidebar keeps the tree"
        );
        assert_eq!(window.find("tab-tasks").selected(), Some(true));
        assert_eq!(window.find("tab-notes").selected(), Some(false));

        // ctrl-t leaves for the note you are in; the tab stays in the strip.
        window.press("ctrl-t", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).tasks_index().is_some());
        assert!(window.try_find("tasks-view").is_none());
        assert_eq!(window.find("tab-notes").selected(), Some(true));

        // Every way in focuses the one tab instead of adding another.
        window.press("ctrl-t", cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("tasks-view").is_none(),
            "Escape leaves Tasks"
        );
        window.press("ctrl-g", cx);
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("go to tasks", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open tasks every way");
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        let tabs = strip(shell);
        assert_eq!(
            tabs.iter().filter(|tab| *tab == "tasks").count(),
            1,
            "{tabs:?}"
        );
        assert_eq!(selected(shell).as_deref(), Some("tasks"));
    });
}

#[gpui_kit::test]
fn the_tasks_tab_restores_in_its_strip_position(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    write(
        &temp.path().join(".ksic/workspace.json"),
        r#"{"tabs":["alpha.md",{"view":"tasks"},"zeta.md"],"active":{"view":"tasks"},"task_filter":"upcoming"}"#,
    );
    let (_, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(strip(shell), ["note:alpha.md", "tasks", "note:zeta.md"]);
        assert_eq!(selected(shell).as_deref(), Some("tasks"));
        assert_eq!(shell.task_filter, TaskFilter::Upcoming);
    });
}
