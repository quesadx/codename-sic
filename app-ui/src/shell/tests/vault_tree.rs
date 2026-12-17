use super::*;

#[test]
fn display_names_hide_or_show_markdown_and_svg_suffixes() {
    assert_eq!(display_name("alpha.md", false), "alpha");
    assert_eq!(display_name("alpha.md", true), "alpha.md");
    assert_eq!(display_name("sketch.svg", false), "sketch");
    assert_eq!(display_name("sketch.svg", true), "sketch.svg");
    assert_eq!(display_name("report.pdf", false), "report.pdf");
    assert_eq!(display_name("report.pdf", true), "report.pdf");
}

#[test]
fn file_icons_follow_common_extensions_case_insensitively() {
    for (name, icon) in [
        ("notes.PDF", "icons/file-text.svg"),
        ("photo.PNG", "icons/file-image.svg"),
        ("main.rs", "icons/file-code.svg"),
        ("config.json", "icons/file-braces.svg"),
        ("track.mp3", "icons/file-music.svg"),
        ("clip.mp4", "icons/file-video-camera.svg"),
        ("backup.tar.gz", "icons/file-archive.svg"),
        ("data.csv", "icons/file-spreadsheet.svg"),
        ("key.pem", "icons/file-key.svg"),
        ("font.woff2", "icons/file-type.svg"),
        ("standup.ics", "icons/calendar.svg"),
        ("Dockerfile", "icons/file.svg"),
        ("blob.bin", "icons/file.svg"),
    ] {
        assert_eq!(file_icon(name), icon, "{name}");
    }
}

#[test]
fn tree_rows_list_other_files_after_drawings_with_type_icons() {
    let folders = vec!["folder".to_owned()];
    let notes = vec!["alpha.md".to_owned()];
    let drawings = vec!["sketch.svg".to_owned()];
    let files = vec![
        "folder/data.CSV".to_owned(),
        "folder/photo.PNG".to_owned(),
        "notes.pdf".to_owned(),
        "unknown.bin".to_owned(),
    ];

    let rows = tree_rows(&folders, &notes, &drawings, &files, &BTreeSet::new(), false);
    let shape: Vec<String> = rows
        .iter()
        .map(|row| match row {
            TreeRow::Folder { path, depth, .. }
            | TreeRow::Note { path, depth, .. }
            | TreeRow::Drawing { path, depth, .. }
            | TreeRow::File { path, depth, .. } => {
                format!("{}{path}", "  ".repeat(*depth))
            }
        })
        .collect();
    assert_eq!(
        shape,
        [
            "folder",
            "  folder/data.CSV",
            "  folder/photo.PNG",
            "alpha.md",
            "sketch.svg",
            "notes.pdf",
            "unknown.bin",
        ]
    );

    let icons: Vec<(&str, &str)> = rows
        .iter()
        .filter_map(|row| match row {
            TreeRow::File { name, icon, .. } => Some((name.as_ref(), *icon)),
            _ => None,
        })
        .collect();
    assert_eq!(
        icons,
        [
            ("data.CSV", "icons/file-spreadsheet.svg"),
            ("photo.PNG", "icons/file-image.svg"),
            ("notes.pdf", "icons/file-text.svg"),
            ("unknown.bin", "icons/file.svg"),
        ]
    );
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

    let rows = tree_rows(&folders, &notes, &[], &[], &collapsed, false);
    let shape: Vec<String> = rows
        .iter()
        .map(|row| match row {
            TreeRow::Folder { path, depth, .. }
            | TreeRow::Note { path, depth, .. }
            | TreeRow::Drawing { path, depth, .. }
            | TreeRow::File { path, depth, .. } => {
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
    let rows = tree_rows(&folders, &notes, &[], &[], &collapsed, false);
    let visible: Vec<usize> = rows
        .iter()
        .filter_map(|row| match row {
            TreeRow::Note { index, .. } => Some(*index),
            TreeRow::Folder { .. } | TreeRow::Drawing { .. } | TreeRow::File { .. } => None,
        })
        .collect();
    // Folders first at the root, so `z/three.md` comes before `root.md`.
    assert_eq!(visible, [3, 2]);
}

#[test]
fn tree_rows_list_a_marker_named_note_like_any_other() {
    let folders = vec!["p".to_owned()];
    let notes = vec!["p/_project.md".to_owned(), "p/note.md".to_owned()];

    let rows = tree_rows(&folders, &notes, &[], &[], &BTreeSet::new(), false);
    let paths: Vec<&str> = rows
        .iter()
        .filter_map(|row| match row {
            TreeRow::Note { path, .. } => Some(path.as_ref()),
            TreeRow::Folder { .. } | TreeRow::Drawing { .. } | TreeRow::File { .. } => None,
        })
        .collect();
    assert_eq!(paths, ["p/_project.md", "p/note.md"]);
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
fn unsupported_file_opens_a_tab_with_an_unsupported_message(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    write(&temp.path().join("report.bin"), "pdf");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("file-report.bin").label(),
            Some("report.bin, file")
        );
        window.click("file-report.bin", cx);
    })
    .expect("open an unsupported file");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("file-unsupported").label(),
            Some("This file type is not supported yet.")
        );
    })
    .expect("show the unsupported message");
    assert_eq!(
        cx.update(|cx| shell.read(cx).selected_file().map(str::to_owned)),
        Some("report.bin".to_owned())
    );
    assert_eq!(
        Workspace::load(temp.path()).tabs,
        [
            TabEntry::note("alpha.md"),
            TabEntry::View(ViewEntry::File {
                path: "report.bin".to_owned()
            }),
        ]
    );

    let (restored_handle, restored) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(restored_handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("file-unsupported").label(),
            Some("This file type is not supported yet.")
        );
    })
    .expect("restore the unsupported file tab");
    assert_eq!(
        cx.update(|cx| restored.read(cx).selected_file().map(str::to_owned)),
        Some("report.bin".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            let index = shell.selected.expect("file tab selected");
            shell.close_tab(index, window, cx);
        });
    })
    .expect("close the file tab");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned()),
        "closing the file tab returns to the note"
    );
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
            .notes()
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
fn rename_moves_event_links_with_the_note_and_its_folder(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("Course/exam.md"), "exam");
    let event = |uid: &str, link: &str| {
        format!(
            "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART:20261125T100000\r\nSUMMARY:{uid}\r\nX-SIC-LINK:{link}\r\nEND:VEVENT\r\n"
        )
    };
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\n{}{}END:VCALENDAR\r\n",
            event("note", "Course/exam.md"),
            event("folder", "Course")
        ),
    );
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("Course/exam.md", "final", window, cx);
        });
    })
    .expect("rename the note");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("Course", "Algorithms", window, cx);
        });
    })
    .expect("rename the folder");
    cx.run_until_parked();

    let ics = fs::read_to_string(temp.path().join("calendar/one.ics")).expect("ics");
    assert!(ics.contains("X-SIC-LINK:Algorithms/final.md"), "{ics}");
    assert!(ics.contains("X-SIC-LINK:Algorithms\r\n"), "{ics}");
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
        assert_eq!(error.role(), Some(Role::Alert));
        let error = error.label().expect("error label");
        assert!(
            error.contains("Vault does not exist"),
            "error was {error:?}"
        );
        assert_eq!(window.find("status-vault").label(), Some("No vault open"));
        assert_eq!(window.find("content").label(), Some("No vault open"));
        window.press("down", cx);
    })
    .expect("render missing vault");
}

#[test]
fn markdown_file_name_canonicalises_the_md_suffix() {
    assert_eq!(markdown_file_name("note"), "note.md");
    assert_eq!(markdown_file_name("note.md"), "note.md");
    assert_eq!(markdown_file_name("note.MD"), "note.md");
    assert_eq!(markdown_file_name("dir/note.Md"), "dir/note.md");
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
        assert_eq!(shell.read(cx).note_count(), 2);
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
fn a_prompt_row_waits_for_a_value_before_it_confirms(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-n", cx);
        window.render_frame(cx);
        let rows = window.find_all_by_role(Role::ListBoxOption);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].label(), Some("Create note"));
        assert_eq!(rows[0].disabled(), Some(true));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("palette").is_some(),
            "an empty prompt does not confirm"
        );
        assert!(window.try_find("new-note-message").is_none());

        window.input("gated", cx);
        window.render_frame(cx);
        let rows = window.find_all_by_role(Role::ListBoxOption);
        assert_ne!(rows[0].disabled(), Some(true));
        window.press("enter", cx);
    })
    .expect("prompt gate");
    cx.run_until_parked();
    assert!(temp.path().join("gated.md").is_file());
}

#[gpui_kit::test]
fn an_optional_prompt_confirms_empty(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_entry_prompt(
                PaletteMode::MoveEntry,
                Some("folder/beta.md".to_owned()),
                None,
                window,
                cx,
            );
        });
        window.render_frame(cx);
        let rows = window.find_all_by_role(Role::ListBoxOption);
        assert_eq!(rows.len(), 1);
        assert_ne!(
            rows[0].disabled(),
            Some(true),
            "empty moves to the vault root"
        );
        window.press("enter", cx);
    })
    .expect("move to root");
    cx.run_until_parked();
    assert!(temp.path().join("beta.md").is_file());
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
                "New note…",
                "New drawing…",
                "New folder…",
                "New note from template…",
                "Open daily note",
                "Save",
                "Rename note…",
                "Move note to trash",
                "Go to note",
                "Search notes",
                "Find in note",
                "Command palette",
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

        window.press("ctrl-shift-n", cx);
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
fn right_clicking_a_tree_note_moves_the_cursor_to_it(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            shell
                .read(cx)
                .vault
                .as_ref()
                .and_then(|vault| vault.selected),
            Some(0)
        );
        window.right_click("note-2", cx);
        window.render_frame(cx);
        assert_eq!(
            shell
                .read(cx)
                .vault
                .as_ref()
                .and_then(|vault| vault.selected),
            Some(2),
            "the menu acts on zeta, so the tree cursor moves there"
        );
        assert_eq!(window.find("note-2").selected(), Some(true));
        assert_eq!(window.find("note-0").selected(), Some(false));
    })
    .expect("right-click a tree note");
}

#[gpui_kit::test]
fn right_clicking_a_tree_folder_clears_the_note_highlight(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.right_click("folder-folder", cx);
        window.render_frame(cx);
        assert_eq!(
            shell
                .read(cx)
                .vault
                .as_ref()
                .and_then(|vault| vault.selected),
            None,
            "the folder menu must not leave a note highlighted"
        );
        assert_eq!(window.find("note-0").selected(), Some(false));
    })
    .expect("right-click a tree folder");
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
        shell.update(cx, |shell, cx| shell.reload_tree(cx));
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
            shell.create_note("gamma", Some("folder"), None, window, cx);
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

#[gpui_kit::test]
fn an_unreadable_vault_file_warns_and_is_left_alone(cx: &mut TestAppContext) {
    let vault = tempfile::tempdir().expect("temp vault");
    let config = tempfile::tempdir().expect("temp config");
    let broken = r#"{"daily_folder": "Journal", "#;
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
    assert_eq!(cx.update(|cx| shell.read(cx).daily_folder.clone()), "Daily");
    assert_eq!(
        fs::read_to_string(vault.path().join(".ksic/settings.json")).expect("settings"),
        broken
    );
}

#[gpui_kit::test]
fn a_note_from_a_template_fills_title_and_date_and_never_overwrites(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("Templates/Lecture.md"),
        "# {{title}}\n\nDate: {{date}}\n",
    );
    write(&temp.path().join("Uni/Week 2.md"), "kept");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let today = jiff::ZonedDateTime::now().date();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.new_from_template(window, cx));
        assert_eq!(
            shell
                .read(cx)
                .palette
                .as_ref()
                .map(|palette| palette.ranked.clone()),
            Some(vec!["Templates/Lecture.md".to_owned()])
        );
        shell.update(cx, |shell, cx| {
            shell.confirm_palette(IndexPath::default().row(0), window, cx)
        });
        window.render_frame(cx);
        window.input("Week 3", cx);
        window.press("enter", cx);
    })
    .expect("create from the template");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("Week 3.md")).expect("note"),
        format!("# Week 3\n\nDate: {today}\n")
    );

    // An existing note is opened as it is, never replaced by the template.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.create_note("Uni/Week 2", None, Some("Templates/Lecture.md"), window, cx)
        });
    })
    .expect("create over an existing note");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("Uni/Week 2.md")).expect("note"),
        "kept"
    );
}

#[gpui_kit::test]
fn new_from_template_without_templates_says_where_to_put_them(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# Note\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.new_from_template(window, cx));
    })
    .expect("no templates");

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.palette.is_none());
        assert!(
            shell
                .notes_notice
                .as_ref()
                .is_some_and(|notice| notice.message.contains("Templates folder"))
        );
    });
}

#[gpui_kit::test]
fn a_second_rename_waits_for_the_running_one(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("a.md"), "a");
    write(&temp.path().join("b.md"), "b");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("a.md", "a2", window, cx);
            shell.rename_entry("b.md", "b2", window, cx);
        });
    })
    .expect("start two renames");
    cx.run_until_parked();

    assert!(temp.path().join("a2.md").is_file());
    assert!(temp.path().join("b.md").is_file(), "the second was refused");
}

#[gpui_kit::test]
fn note_names_refuse_the_characters_that_break_a_wikilink(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    for name in ["C# basics", "a|b", "x^y", "[odd]"] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            shell.update(cx, |shell, cx| {
                shell.create_note(name, None, None, window, cx)
            });
        })
        .expect("refused name");
        assert!(
            !temp.path().join(format!("{name}.md")).exists(),
            "{name} was created"
        );
        cx.update(|cx| {
            let message = shell.read(cx).entry_message.clone().expect("refusal");
            assert!(message.contains("# | ^ [ ]"), "{message}");
        });
    }
}

#[gpui_kit::test]
fn the_palette_rename_command_opens_the_rename_prompt(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Commands, window, cx);
            let row = shell
                .command_list()
                .iter()
                .position(|(label, _)| *label == "Rename note")
                .expect("rename command");
            shell.confirm_palette(IndexPath::default().row(row), window, cx);
        });
    })
    .expect("run the command");

    assert_eq!(
        cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode)),
        Some(PaletteMode::RenameNote)
    );
}

#[gpui_kit::test]
fn the_palette_finds_trash_commands_by_delete(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Commands, window, cx);
        });
        window.render_frame(cx);
        window.input("delete", cx);
        window.render_frame(cx);
        assert!(
            !window.find_all_by_label("Move note to trash").is_empty(),
            "delete should list the trash command"
        );
    })
    .expect("search the palette");
}

#[gpui_kit::test]
fn wheel_steps_glide_in_the_notes_tree(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    for index in 0..100 {
        write(&temp.path().join(format!("note{index:03}.md")), "# Note\n");
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let wheel = gpui_kit::ScrollDelta::Lines(point(0., -3.));
    let offset = |cx: &mut TestAppContext| {
        cx.update(|cx| shell.read(cx).tree_scroll.0.borrow().base_handle.offset().y)
    };

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.scroll("note-list", wheel, cx);
    })
    .expect("one wheel step");
    // The step is taken back and replayed over the entrance figure.
    assert!(offset(cx) > px(-1.), "the tree jumped: {:?}", offset(cx));
    let mut settled = px(0.);
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(5));
        cx.update_window(handle, |_, window, cx| {
            window.simulate_next_frame(cx);
            window.render_frame(cx);
        })
        .expect("a glide frame");
        settled = offset(cx);
    }
    assert!(
        settled < px(-20.),
        "the tree glide did not arrive: {settled:?}"
    );

    cx.update(|cx| shell.update(cx, |shell, cx| shell.toggle_smooth_scroll(cx)));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.scroll("note-list", wheel, cx);
    })
    .expect("a step with smooth scrolling off");
    assert!(
        offset(cx) < settled - px(20.),
        "the tree step did not jump: {:?} from {settled:?}",
        offset(cx)
    );
}

#[gpui_kit::test]
fn dragging_a_note_onto_a_folder_moves_it(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("note-0").bounds().center();
        let to = window.find("folder-folder").bounds().center();
        window.drag(from, to, cx);
    })
    .expect("drag the note into the folder");
    cx.run_until_parked();

    assert!(temp.path().join("folder/alpha.md").is_file());
    assert!(!temp.path().join("alpha.md").exists());
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/alpha.md".to_owned()),
        "the open tab follows the drop"
    );
    let notice = cx
        .update(|cx| shell.read(cx).notes_notice.clone())
        .expect("move notice");
    assert_eq!(notice.tone, NoticeTone::Info);
    assert!(
        notice.message.contains("Moved alpha.md"),
        "{}",
        notice.message
    );
}

#[gpui_kit::test]
fn dragging_a_row_to_the_empty_tree_area_moves_it_to_the_root(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("note-1").bounds().center();
        let list = window.find("note-list").bounds();
        let to = point(list.center().x, list.bottom() - px(12.));
        window.drag(from, to, cx);
    })
    .expect("drag the note to the root area");
    cx.run_until_parked();

    assert!(temp.path().join("beta.md").is_file());
    assert!(!temp.path().join("folder/beta.md").exists());
}

#[gpui_kit::test]
fn dragging_a_folder_into_itself_or_a_folder_into_its_own_folder_is_refused(
    cx: &mut TestAppContext,
) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("outer/inner/note.md"), "note");
    write(&temp.path().join("other/keep.md"), "keep");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let outer = window.find("folder-outer").bounds().center();
        let inner = window.find("folder-outer/inner").bounds().center();
        window.drag(outer, inner, cx);
    })
    .expect("drag a folder into its child");
    cx.run_until_parked();
    assert!(temp.path().join("outer/inner/note.md").is_file());
    assert!(!temp.path().join("outer/inner/outer").exists());

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Dropping a note on the folder it already lives in is a no-op.
        let note = window.find("note-1").bounds().center();
        let same_folder = window.find("folder-outer/inner").bounds().center();
        window.drag(note, same_folder, cx);
    })
    .expect("drag a note into its current folder");
    cx.run_until_parked();
    assert!(temp.path().join("outer/inner/note.md").is_file());
    assert_eq!(
        cx.update(|cx| shell.read(cx).notes_notice.as_ref().map(|n| n.tone)),
        None
    );
}

#[gpui_kit::test]
fn dragging_a_folder_onto_another_folder_moves_it(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("outer/note.md"), "note");
    write(&temp.path().join("other/keep.md"), "keep");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("folder-outer").bounds().center();
        let to = window.find("folder-other").bounds().center();
        window.drag(from, to, cx);
    })
    .expect("drag the folder into another folder");
    cx.run_until_parked();

    assert!(temp.path().join("other/outer/note.md").is_file());
    assert!(!temp.path().join("outer").exists());
}

#[gpui_kit::test]
fn dragging_a_linked_note_refuses_when_a_linking_note_is_dirty(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "alpha");
    write(&temp.path().join("folder/keep.md"), "keep");
    write(&temp.path().join("beta.md"), "See [alpha](alpha.md).\n");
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
        window.render_frame(cx);
        let from = window.find("note-0").bounds().center();
        let to = window.find("folder-folder").bounds().center();
        window.drag(from, to, cx);
    })
    .expect("drag the linked note");
    cx.run_until_parked();

    assert!(temp.path().join("alpha.md").is_file());
    assert!(!temp.path().join("folder/alpha.md").exists());
    let notice = cx
        .update(|cx| shell.read(cx).notes_notice.clone())
        .expect("refusal notice");
    assert_eq!(notice.tone, NoticeTone::Danger);
    assert!(
        notice.message.contains("save beta.md"),
        "{}",
        notice.message
    );
}

#[gpui_kit::test]
fn dragging_a_note_onto_another_note_moves_it_to_that_notes_folder(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "alpha");
    write(&temp.path().join("folder/target.md"), "target");
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("note-0").bounds().center();
        let to = window.find("note-1").bounds().center();
        window.drag(from, to, cx);
    })
    .expect("drag alpha onto the folder note");
    cx.run_until_parked();

    assert!(temp.path().join("folder/alpha.md").is_file());
    assert!(!temp.path().join("alpha.md").exists());
}

#[gpui_kit::test]
fn drag_preview_lifts_on_the_entrance_figure_and_highlights_a_folder(cx: &mut TestAppContext) {
    use gpui_kit::MouseButton;
    use gpui_kit::test::TestEventExt as _;

    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let (from, to) = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            (
                window.find("note-0").bounds().center(),
                window.find("folder-folder").bounds().center(),
            )
        })
        .expect("row bounds");

    let opening = cx
        .update_window(handle, |_, window, cx| {
            window.pointer_down(from, MouseButton::Left, cx);
            window.pointer_move(point(from.x + px(8.), from.y), Some(MouseButton::Left), cx);
            assert_eq!(
                shell.read(cx).tree_drag.as_ref().map(|path| path.as_ref()),
                Some("alpha.md")
            );
            assert!(window.try_find("tree-drag-preview").is_some());
            window.find("tree-drag-preview").bounds().origin.y
        })
        .expect("grab a row");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    let mid = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("tree-drag-preview").bounds().origin.y
        })
        .expect("mid-enter frame");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    let settled = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("tree-drag-preview").bounds().origin.y
        })
        .expect("settled preview");

    assert!(
        opening < mid && mid < settled,
        "the preview lifts on the entrance figure: {opening:?}, {mid:?}, {settled:?}"
    );

    let spot = cx
        .update_window(handle, |_, window, cx| {
            window.pointer_move(to, Some(MouseButton::Left), cx);
            assert_eq!(
                shell.read(cx).tree_drop.as_ref().map(|path| path.as_ref()),
                Some("folder")
            );
            point(px(600.), px(500.))
        })
        .expect("valid folder target");
    cx.update_window(handle, |_, window, cx| {
        window.pointer_move(spot, Some(MouseButton::Left), cx);
        window.pointer_up(spot, MouseButton::Left, cx);
    })
    .expect("cancel the drag");
    cx.run_until_parked();
    assert!(temp.path().join("alpha.md").is_file());
    assert!(!temp.path().join("folder/alpha.md").exists());
}

#[gpui_kit::test]
fn dragging_a_row_near_the_tree_edge_autoscrolls(cx: &mut TestAppContext) {
    use gpui_kit::MouseButton;
    use gpui_kit::test::TestEventExt as _;

    let temp = tempfile::tempdir().expect("temp vault");
    for index in 0..100 {
        write(&temp.path().join(format!("note{index:03}.md")), "# Note\n");
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let (from, edge) = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let from = window.find("note-0").bounds().center();
            let list = window.find("note-list").bounds();
            (from, point(list.center().x, list.bottom() - px(6.)))
        })
        .expect("row and list bounds");

    cx.update_window(handle, |_, window, cx| {
        window.pointer_down(from, MouseButton::Left, cx);
        window.pointer_move(point(from.x + px(8.), from.y), Some(MouseButton::Left), cx);
        window.pointer_move(edge, Some(MouseButton::Left), cx);
    })
    .expect("hold the drag at the bottom edge");

    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(5));
        cx.update_window(handle, |_, window, cx| {
            window.simulate_next_frame(cx);
            window.render_frame(cx);
        })
        .expect("an autoscroll frame");
    }
    let offset = cx.update(|cx| shell.read(cx).tree_scroll.0.borrow().base_handle.offset().y);
    assert!(offset < px(-2.), "the tree did not autoscroll: {offset:?}");

    let outside = point(px(600.), px(500.));
    cx.update_window(handle, |_, window, cx| {
        window.pointer_move(outside, Some(MouseButton::Left), cx);
        window.pointer_up(outside, MouseButton::Left, cx);
    })
    .expect("cancel the drag");
    cx.run_until_parked();
    assert!(cx.update(|cx| shell.read(cx).tree_drag_scroll.is_none()));
}

#[gpui_kit::test]
fn dragging_a_note_onto_a_folder_with_the_same_name_refuses(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "root alpha");
    write(&temp.path().join("folder/alpha.md"), "folder alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window.find("note-0").bounds().center();
        let to = window.find("folder-folder").bounds().center();
        window.drag(from, to, cx);
    })
    .expect("drag the clashing note");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("root alpha"),
        "root alpha"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("folder/alpha.md")).expect("folder alpha"),
        "folder alpha"
    );
    let notice = cx
        .update(|cx| shell.read(cx).notes_notice.clone())
        .expect("clash notice");
    assert_eq!(notice.tone, NoticeTone::Danger);
    assert!(
        notice.message.contains("already exists"),
        "{}",
        notice.message
    );
}
