use super::*;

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
        cx.update(|cx| shell.read(cx).note_at(0).scroll.offset().y < px(0.)),
        "the long note did not scroll"
    );

    emit_editor_event(&shell, EditorEvent::OpenLink("short.md".into()), cx);
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "short.md");
    assert_eq!(
        cx.update(|cx| shell.read(cx).note_at(0).scroll.offset().y),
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
