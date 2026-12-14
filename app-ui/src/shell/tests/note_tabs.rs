use super::*;

#[gpui_kit::test]
fn tab_strip_and_status_bar_span_their_regions(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
        window.render_frame(cx);

        let strip = window.find("tab-strip").bounds();
        let mode = window.find("note-mode").bounds();
        assert_eq!(mode.right(), strip.right(), "the tab bar fills the strip");
        // The kit sizes a Tab at 32px whatever the rem size; a rem-sized strip
        // leaves bands of bar above and below the tab at any other zoom.
        assert_eq!(
            strip.size.height,
            px(32.),
            "the strip matches the kit's tab height"
        );
        assert_eq!(
            mode.size.height, strip.size.height,
            "the mode toggle fills the strip"
        );

        let status = window.find("status").bounds();
        let vault = window.find("status-vault").bounds();
        assert_eq!(
            vault.size.height, status.size.height,
            "the status cells fill the bar"
        );
        let chars = window.find("status-chars").bounds();
        assert!(
            chars.origin.x > vault.right(),
            "the char count rides with the right-hand editor facts"
        );
    })
    .expect("render chrome");
}

#[gpui_kit::test]
fn empty_tab_strip_hides_the_tab_menu(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("more").is_some(),
            "the strip has a tab menu while a tab is open"
        );
        window.press("ctrl-w", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("more").is_none(),
            "an empty strip has no tab menu"
        );
    })
    .expect("close the last tab");
}

#[gpui_kit::test]
fn first_tab_merges_with_the_pane_seam(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let seam = window.find("tab-seam").bounds();
        let strip = window.find("tab-strip").bounds();
        assert_eq!(seam.left(), strip.left());
        assert_eq!(seam.size.height, strip.size.height);

        // Open the second note in a tab: only the first note tab meets the seam.
        window.press("home", cx);
        window.press("ctrl-shift-enter", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("tab-seam").is_none(),
            "a tab after the first has a strip edge, not a pane seam"
        );
    })
    .expect("render tab seam");
}

#[gpui_kit::test]
fn switching_notes_paints_the_new_note_without_a_loading_frame(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("up", cx);
        window.press("enter", cx);
        // No `run_until_parked`: the very next frame must already be the new note.
        window.render_frame(cx);

        assert!(
            window.try_find("note-loading").is_none(),
            "the switch showed the loading state"
        );
        assert!(window.try_find("note-editor").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("2 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("10 chars"),
            "the char count paints with the new note"
        );
        assert!(window.try_find("status-caret").is_some());
    })
    .expect("render switched note");

    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn plain_opens_replace_and_activate_without_duplicating(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("open beta");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["folder/beta.md"]
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("open alpha");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| tab_paths(shell.read(cx))), ["alpha.md"]);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("reopen beta");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["folder/beta.md"]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn ctrl_click_opens_a_tab_and_keeps_a_dirty_background_buffer(cx: &mut TestAppContext) {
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
    .expect("ctrl-click beta");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md", "folder/beta.md"]
    );

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("activate alpha");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("tab-dirty:folder/beta.md").is_some());
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert!(editor_value(shell.read(cx), cx).ends_with('!'));
    })
    .expect("return to the dirty tab");
}

#[gpui_kit::test]
fn ctrl_shift_enter_opens_the_selected_note_in_a_new_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("home", cx);
        window.press("ctrl-shift-enter", cx);
    })
    .expect("new tab from sidebar");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md", "folder/beta.md"]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn ctrl_w_and_ctrl_tab_work_from_the_editor(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("home", cx);
        window.press("ctrl-shift-enter", cx);
        window.render_frame(cx);
        // The editor owns focus now; the app bindings still resolve.
        window.press("ctrl-tab", cx);
    })
    .expect("cycle backward from the editor");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-tab", cx);
    })
    .expect("cycle forward from the editor");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-w", cx);
    })
    .expect("close the active tab");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md".to_owned()]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );
}

#[gpui_kit::test]
fn ctrl_shift_enter_opens_a_quick_switcher_row_in_a_new_tab(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("another", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-enter", cx))
        .expect("new tab from search");
    cx.run_until_parked();

    assert_eq!(
        cx.update(|cx| tab_paths(shell.read(cx))),
        ["alpha.md", "folder/beta.md"]
    );
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
}

#[gpui_kit::test]
fn dirty_replace_cancel_and_discard_keep_their_contract(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let on_disk = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        window.click("replace-cancel", cx);
        window.render_frame(cx);
    })
    .expect("cancel replace");
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("alpha.md".to_owned())
    );
    assert!(cx.update(|cx| shell.read(cx).pending_replace.is_none()));
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        window.click("replace-discard", cx);
    })
    .expect("discard replace");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 1);
}

#[gpui_kit::test]
fn replace_prompt_is_modal_and_escape_cancels(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    cx.update(|cx| {
        shell.update(cx, |shell, _| {
            shell.active_tab_mut().expect("active tab").message = Some("stale".to_owned());
        });
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
        assert!(
            window.try_find("note-message").is_none(),
            "the prompt replaces the previous message"
        );

        // The dialog owns the window: a ctrl-click behind it cannot open a tab.
        window.click_with_options(
            "note-1",
            ClickOptions::new()
                // Full-width rows put the row centre under the dialog; click the
                // part the backdrop covers.
                .with_offset(point(px(6.), px(6.)))
                .with_modifiers(Modifiers {
                    control: true,
                    ..Default::default()
                }),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(tab_paths(shell.read(cx)), ["alpha.md"]);
        // The backdrop is Cancel, so the prompt is gone without opening anything.
        assert!(window.try_find("replace-prompt").is_none());

        // Reopen it and cancel with Escape.
        window.click("note-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_none());
    })
    .expect("modal replace prompt");
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.pending_replace.is_none());
        assert_eq!(tab_paths(shell), ["alpha.md"]);
        assert_eq!(active_path(shell).as_deref(), Some("alpha.md"));
    });

    // Cancelling is not a lock: the same row still opens in a new tab.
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
    .expect("new tab after cancel");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(tab_paths(shell), ["alpha.md", "folder/beta.md"]);
        assert_eq!(active_path(shell).as_deref(), Some("folder/beta.md"));
    });
}

#[gpui_kit::test]
fn dirty_replace_save_conflict_keeps_the_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    write(&alpha, "changed elsewhere\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        window.render_frame(cx);
        window.click("replace-save", cx);
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_none());
        assert!(window.try_find("note-conflict").is_some());
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(editor_value(shell.read(cx), cx).ends_with('!'));
    })
    .expect("conflicted replace save");
    assert_eq!(
        fs::read_to_string(&alpha).expect("disk note"),
        "changed elsewhere\n"
    );
}

#[gpui_kit::test]
fn tab_switch_preserves_dirty_text_caret_and_mode(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    set_caret(&shell, 8, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        window.press("ctrl-shift-enter", cx);
    })
    .expect("preview then new tab");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("return to alpha");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
        assert!(tab_dirty(window, shell.read(cx), cx));
        let editor = active_editor(shell.read(cx));
        assert_eq!(editor.read(cx).cursor(), 8);
        assert!(editor.read(cx).value().ends_with('!'));

        window.press("f5", cx);
        window.press("ctrl-z", cx);
        assert!(!editor.read(cx).value().ends_with('!'));
        window.press("ctrl-y", cx);
        assert!(editor.read(cx).value().ends_with('!'));
    })
    .expect("alpha tab state");
}

#[test]
fn tab_labels_use_the_shortest_unique_name() {
    assert_eq!(
        tab_labels(&["unique.md", "folder/other.md"]),
        ["unique.md", "other.md"]
    );
    assert_eq!(
        tab_labels(&["a/note.md", "b/note.md"]),
        ["a/note.md", "b/note.md"]
    );
    // The last directory alone can still collide; fall back to the full path.
    assert_eq!(
        tab_labels(&["a/deep/note.md", "b/deep/note.md"]),
        ["a/deep/note.md", "b/deep/note.md"]
    );
}

#[gpui_kit::test]
fn closing_tabs_selects_the_right_neighbour(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    for id in ["note-1", "note-2"] {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click_with_modifiers(
                id,
                Modifiers {
                    control: true,
                    ..Default::default()
                },
                cx,
            );
        })
        .expect("open extra tabs");
    }
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 3);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:ahme.md", cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "closing a background tab must not steal editor focus"
        );
    })
    .expect("close inactive tab");
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 2);
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("zeta.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:zeta.md", cx);
    })
    .expect("close active tab");
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 1);
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("Home.md".to_owned())
    );
}

#[gpui_kit::test]
fn a_late_load_cannot_populate_a_replaced_or_closed_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            // The alpha read is in flight when the tab is repointed.
            shell.start_load(0, window, cx);
            shell.note_at_mut(0).path = "zeta.md".to_owned();
        });
    })
    .expect("repoint a loading tab");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.note_at(0).path, "zeta.md");
        assert!(
            matches!(shell.note_at(0).body, NoteBody::Loading),
            "the alpha read must not land in zeta's tab"
        );
    });

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.start_load(0, window, cx);
            shell.close_tab(0, window, cx);
        });
    })
    .expect("close a loading tab");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 0);
}

#[gpui_kit::test]
fn dirty_close_dialog_cancels_discards_and_saves(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let on_disk = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        let prompt = window.find("close-prompt");
        assert!(
            prompt.label().is_some_and(|text| text.contains("alpha.md")),
            "the dialog names the note"
        );
        let body = prompt.bounds();
        let discard = window.find("close-discard").bounds();
        let cancel = window.find("close-cancel").bounds();
        let save = window.find("close-save").bounds();
        assert_eq!(
            discard.left(),
            body.left(),
            "Discard starts at the footer's leading edge"
        );
        assert!(
            discard.right() < cancel.left(),
            "Cancel follows the destructive result"
        );
        assert!(
            cancel.right() < save.left(),
            "Save sits at the trailing edge"
        );
        assert_eq!(
            save.right(),
            body.right(),
            "the primary result ends at the footer's trailing edge"
        );
        assert_eq!(shell.read(cx).close_prompt.as_deref(), Some("alpha.md"));
        window.click("close-cancel", cx);
        window.render_frame(cx);
    })
    .expect("cancel a dirty close");
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 1);
    assert!(cx.update(|cx| shell.read(cx).close_prompt.is_none()));
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

    // Escape is Cancel: it must clear the guard so the next close works.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        assert!(window.try_find("close-prompt").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("close-prompt").is_none());
    })
    .expect("escape a dirty close");
    assert!(cx.update(|cx| shell.read(cx).close_prompt.is_none()));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("close-discard", cx);
    })
    .expect("discard a dirty close");
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 0);
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);
}

#[gpui_kit::test]
fn dirty_close_dialog_saves_and_keeps_a_conflict(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("close-save", cx);
    })
    .expect("save a dirty close");
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 0);
    assert!(
        fs::read_to_string(&alpha).expect("alpha").ends_with('!'),
        "Save writes before closing"
    );

    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "more", cx);
    write(&alpha, "changed elsewhere\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("close-save", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).close_prompt.is_none());
        assert_eq!(shell.read(cx).note_count(), 1, "the buffer stays open");
        assert!(window.try_find("note-conflict").is_some());
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
    })
    .expect("conflicted save on close");
    assert_eq!(
        fs::read_to_string(&alpha).expect("alpha"),
        "changed elsewhere\n"
    );
}

#[gpui_kit::test]
fn unsaved_dialog_enter_saves_the_primary_action(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        assert!(window.try_find("close-prompt").is_some());
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .expect("enter saves");
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 0);
    assert!(
        fs::read_to_string(&alpha).expect("alpha").ends_with('!'),
        "Enter takes the primary Save action"
    );
    assert!(cx.update(|cx| shell.read(cx).close_prompt.is_none()));
}

#[gpui_kit::test]
fn quit_dialog_and_background_writes_guard_every_dirty_tab(cx: &mut TestAppContext) {
    let temp = task_fixture();
    let original = fs::read_to_string(temp.path().join("alpha.md")).expect("alpha fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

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
    .expect("second tab");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).quit_prompt_open);
        assert!(window.try_find("quit-prompt").is_some());
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md"),
            "opening the dialog does not activate the dirty tab"
        );
        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
        assert!(window.try_find("quit-prompt").is_none());
    })
    .expect("quit dialog cancelled");
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        Some("folder/beta.md".to_owned())
    );

    open_tasks_tab(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("space", cx);
    })
    .expect("background toggle refused");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("alpha"),
        original
    );
}

#[gpui_kit::test]
fn closing_the_last_tab_offers_a_new_note(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-editor").is_none());
        assert!(window.try_find("content-empty").is_some());
        assert!(window.try_find("new-tab").is_none());

        window.click("content-new-note", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewNote)
        );
        window.press("escape", cx);
    })
    .expect("empty content offers a new note");
}

#[gpui_kit::test]
fn quit_dialog_closes_the_palette_and_cancel_returns_editor_focus(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        window.render_frame(cx);
        assert!(window.try_find("palette").is_some());
        window.press("ctrl-q", cx);
    })
    .expect("quit from the palette");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).palette.is_none());
        assert!(window.try_find("quit-prompt").is_some());
        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
    })
    .expect("cancel restores editor focus");
}

#[gpui_kit::test]
fn search_focuses_an_already_open_tab(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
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
    .expect("open beta tab");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 2);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("open hit");
    cx.run_until_parked();

    let (path, text, selected) = cx.update(|cx| {
        let shell = shell.read(cx);
        let editor = active_editor(shell);
        (
            active_path(shell),
            editor.read(cx).value().to_string(),
            editor.read(cx).cursor(),
        )
    });
    assert_eq!(path, Some("alpha.md".to_owned()));
    assert_eq!(cx.update(|cx| shell.read(cx).note_count()), 2);
    let expected = text.find("needle").expect("needle offset");
    assert_eq!(selected, expected);
}

#[gpui_kit::test]
fn tab_clicks_hide_calendar_and_project_dashboards(cx: &mut TestAppContext) {
    let (temp, _, _) = calendar_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        assert!(!shell.read(cx).active_tab().expect("note").preview);
        window.click(0usize, cx);
        window.render_frame(cx);
    })
    .expect("tab from calendar");
    assert!(cx.update(|cx| shell.read(cx).calendar_tab().is_some()));
    assert!(cx.update(|cx| !shell.read(cx).view_active()));

    open_calendar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        window.click(0usize, cx);
        window.render_frame(cx);
        assert!(window.try_find("calendar-editor").is_some());
        let message = window
            .find("calendar-editor-message")
            .label()
            .expect("editor refusal")
            .to_owned();
        assert!(message.contains("Save or cancel"), "{message:?}");
    })
    .expect("tab refused during event draft");
}

#[gpui_kit::test]
fn live_and_source_modes_are_per_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-m", cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("folder/beta.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open a second tab");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));

        shell.update(cx, |shell, cx| shell.activate_tab(0, window, cx));
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(SOURCE_MODE));

        shell.update(cx, |shell, cx| shell.activate_tab(1, window, cx));
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
    })
    .expect("per-tab modes");
}

#[gpui_kit::test]
fn quit_dialog_cancels_discards_and_saves_all_dirty_tabs(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let beta = temp.path().join("folder/beta.md");
    let alpha_on_disk = fs::read_to_string(&alpha).expect("alpha");
    let beta_on_disk = fs::read_to_string(&beta).expect("beta");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " one", cx);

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
    .expect("second dirty tab");
    cx.run_until_parked();
    append_to_editor(handle, " two", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        let prompt = window.find("quit-prompt");
        let label = prompt.label().expect("quit prompt text");
        assert!(label.contains("2 notes"), "{label:?}");
        assert!(label.contains("alpha.md"), "{label:?}");
        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
    })
    .expect("cancel quit");
    assert_eq!(
        fs::read_to_string(&alpha).expect("alpha"),
        alpha_on_disk,
        "cancel must not write"
    );
    assert_eq!(
        fs::read_to_string(&beta).expect("beta"),
        beta_on_disk,
        "cancel must not write"
    );

    // Escape must clear the guard, or no later quit could prompt again.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        assert!(window.try_find("quit-prompt").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("quit-prompt").is_none());
    })
    .expect("escape quit");
    assert!(!cx.update(|cx| shell.read(cx).quit_prompt_open));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        window.click("quit-discard", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
    })
    .expect("discard quit");
    assert_eq!(
        fs::read_to_string(&alpha).expect("alpha"),
        alpha_on_disk,
        "discard must not write"
    );
    assert_eq!(
        fs::read_to_string(&beta).expect("beta"),
        beta_on_disk,
        "discard must not write"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        window.click("quit-save", cx);
    })
    .expect("save and quit");
    cx.run_until_parked();
    assert!(!cx.update(|cx| shell.read(cx).quit_prompt_open));
    assert!(cx.update(|cx| shell.read(cx).notes().all(|tab| !tab.dirty)));
    assert!(fs::read_to_string(&alpha).expect("alpha").ends_with(" one"));
    assert!(fs::read_to_string(&beta).expect("beta").ends_with(" two"));
}

#[gpui_kit::test]
fn quit_dialog_save_conflict_keeps_the_app_on_the_tab(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " quit", cx);
    write(&alpha, "changed elsewhere\n");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        window.click("quit-save", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("note-conflict").is_some());
        assert_eq!(shell.read(cx).note_count(), 1);
    })
    .expect("quit with a save conflict");
    assert_eq!(
        fs::read_to_string(&alpha).expect("disk note"),
        "changed elsewhere\n"
    );
}

#[gpui_kit::test]
fn reload_keeps_open_dirty_tabs_and_a_deleted_file_is_a_conflict(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let alpha = temp.path().join("alpha.md");
    let beta = temp.path().join("folder/beta.md");
    let alpha_on_disk = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " kept", cx);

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
    .expect("second dirty tab");
    cx.run_until_parked();
    append_to_editor(handle, " kept", cx);
    fs::remove_file(&beta).expect("remove beta on disk");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.reload(window, cx));
    })
    .expect("reload notes");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let shell = shell.read(cx);
        assert_eq!(tab_paths(shell), ["alpha.md", "folder/beta.md"]);
        assert_eq!(active_path(shell).as_deref(), Some("folder/beta.md"));
        assert!(editor_value(shell, cx).ends_with(" kept"));
        assert!(!beta.exists(), "reload must not recreate a deleted note");

        window.press("ctrl-s", cx);
    })
    .expect("save the deleted tab");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_some());
    })
    .expect("deleted tab keeps its buffer and conflicts on save");
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), alpha_on_disk);
}

#[gpui_kit::test]
fn external_change_adds_new_files_and_keeps_a_dirty_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, " kept", cx);
    fs::write(temp.path().join("pulled.md"), "# Pulled\n").expect("outside note");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.external_change(window, cx));
    })
    .expect("external change");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let shell = shell.read(cx);
        let notes = &shell.vault.as_ref().expect("vault").notes;
        assert!(notes.iter().any(|note| note == "pulled.md"));
        assert!(editor_value(shell, cx).ends_with(" kept"));
    })
    .expect("new file listed, buffer kept");
}

#[gpui_kit::test]
fn external_change_reloads_a_clean_tab_but_not_a_dirty_one(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    fs::write(temp.path().join("alpha.md"), "# Alpha pulled\n").expect("outside edit");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.external_change(window, cx));
    })
    .expect("external change");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let shell = shell.read(cx);
        assert_eq!(editor_value(shell, cx), "# Alpha pulled\n");
        assert!(!tab_dirty(window, shell, cx), "the reload is not an edit");
    })
    .expect("clean tab followed the disk");

    append_to_editor(handle, " mine", cx);
    fs::write(temp.path().join("alpha.md"), "# Alpha again\n").expect("second outside edit");
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.external_change(window, cx));
    })
    .expect("external change");
    cx.run_until_parked();
    cx.update(|cx| assert!(editor_value(shell.read(cx), cx).ends_with(" mine")));
}

#[gpui_kit::test]
fn a_saved_workspace_restores_tabs_and_folded_folders(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    write(
        &temp.path().join(".ksic/workspace.json"),
        r#"{"tabs":["folder/beta.md","alpha.md","gone.md"],"active":"alpha.md","collapsed":["folder"]}"#,
    );
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let (paths, active, collapsed) = cx.update(|cx| {
        let shell = shell.read(cx);
        (
            shell
                .notes()
                .map(|tab| tab.path.clone())
                .collect::<Vec<_>>(),
            shell.active_note_path(),
            shell.collapsed.clone(),
        )
    });
    assert_eq!(
        paths,
        vec!["folder/beta.md".to_owned(), "alpha.md".to_owned()],
        "missing notes are skipped and the saved order kept"
    );
    assert_eq!(active.as_deref(), Some("alpha.md"));
    assert_eq!(collapsed, BTreeSet::from(["folder".to_owned()]));
}

#[gpui_kit::test]
fn tab_changes_are_saved_to_the_workspace(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
            shell.activate_tab(0, window, cx);
            shell.toggle_folder("folder", cx);
        });
    })
    .expect("change the workspace");
    cx.run_until_parked();

    let workspace = Workspace::load(temp.path());
    assert_eq!(
        workspace.tabs,
        vec![TabEntry::note("alpha.md"), TabEntry::note("zeta.md")]
    );
    assert_eq!(workspace.active, Some(TabEntry::note("alpha.md")));
    assert_eq!(workspace.collapsed, BTreeSet::from(["folder".to_owned()]));
}
