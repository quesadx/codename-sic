use super::*;

#[test]
fn word_count_splits_on_whitespace() {
    let count = WordCount::new("alpha beta gamma");
    assert_eq!(count.count(), 3);
    assert_eq!(count.chars(), 16);
    let count = WordCount::new("héllo wörld");
    assert_eq!(count.count(), 2);
    assert_eq!(count.chars(), 11, "characters, not bytes");
    let count = WordCount::new("  \n\t ");
    assert_eq!(count.count(), 0);
    assert_eq!(count.chars(), 5);
    assert_eq!(WordCount::new("").chars(), 0);
}

#[test]
fn count_labels_pluralize_zero_one_and_many() {
    assert_eq!(count_label(0, "char"), "0 chars");
    assert_eq!(count_label(1, "char"), "1 char");
    assert_eq!(count_label(2, "char"), "2 chars");
}

#[gpui_kit::test]
fn note_editors_hide_the_block_drag_grip(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (_, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        assert!(
            !active_editor(shell.read(cx)).read(cx).grip_visible(),
            "ksic hides the gutter grip on every note editor"
        );
    });
}

#[gpui_kit::test]
fn the_focused_caret_blinks(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let editor = cx.update(|cx| active_editor(shell.read(cx)));

    cx.update_window(handle, |_, window, cx| {
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        window.render_frame(cx);
    })
    .expect("focus the note editor");
    assert!(cx.update(|cx| editor.read(cx).cursor_visible()));

    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(!cx.update(|cx| editor.read(cx).cursor_visible()));

    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(cx.update(|cx| editor.read(cx).cursor_visible()));

    // Blur and refocus without moving the caret: the blink restarts.
    cx.update_window(handle, |_, window, cx| {
        let shell_focus = shell.read(cx).focus.clone();
        window.focus(&shell_focus, cx);
        window.render_frame(cx);
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        window.render_frame(cx);
    })
    .expect("refocus the note editor");
    assert!(cx.update(|cx| editor.read(cx).cursor_visible()));
    cx.executor().advance_clock(Duration::from_millis(500));
    cx.run_until_parked();
    assert!(!cx.update(|cx| editor.read(cx).cursor_visible()));
}

#[gpui_kit::test]
fn selecting_a_note_loads_text_hash_and_counts(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let (path, content) = cx.update(|cx| loaded_note(shell.read(cx), cx));
    assert_eq!(path, "alpha.md");
    assert_eq!(content.text, "# Alpha\n\n- one\n- two");
    assert_eq!(
        content,
        Vault::open(temp.path())
            .expect("open fixture")
            .read_note("alpha.md")
            .expect("read fixture")
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("note-editor").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("20 chars"),
            "the char count rides in the right group"
        );
    })
    .expect("render note");
}

#[gpui_kit::test]
fn the_char_count_belongs_to_the_notes_pane(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("status-chars").is_some());
    })
    .expect("notes status");
    open_calendar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).calendar_surface());
        assert!(
            shell.read(cx).active_tab().is_some(),
            "the note tab stays open behind the calendar"
        );
        assert!(
            window.try_find("status-chars").is_none(),
            "the calendar owns the bar"
        );
    })
    .expect("calendar status");
}

#[gpui_kit::test]
fn word_count_follows_edits_and_undo(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
    })
    .expect("initial counts");

    append_to_editor(handle, " more", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("7 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("25 chars"),
            "the char count follows the edit"
        );
        assert!(tab_dirty(window, shell.read(cx), cx));
        window.press("ctrl-z", cx);
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("20 chars"),
            "undo restores the char count"
        );
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("edit and undo");
}

#[gpui_kit::test]
fn an_idle_frame_does_not_rescan_the_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // A planted count survives a frame while the buffer and saved text are unchanged.
        shell.update(cx, |shell, _| {
            let note = shell.active_tab_mut().expect("active note");
            assert!(note.counted.is_some(), "the first frame settles the counts");
            note.words = WordCount {
                count: 999,
                chars: 999,
            };
        });
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("999 words"), "status was {status:?}");
    })
    .expect("idle frames");

    // An edit changes the content generation, so the next frame counts for real.
    append_to_editor(handle, " more", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("7 words"), "status was {status:?}");
    })
    .expect("edit frame");
}

#[gpui_kit::test]
fn deleting_typed_text_clears_the_dirty_state(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    append_to_editor(handle, "x", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(tab_dirty(window, shell.read(cx), cx));

        window.press("backspace", cx);
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("6 words"), "status was {status:?}");
    })
    .expect("type and delete");
}

#[gpui_kit::test]
fn switching_notes_replaces_text_and_hash(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let first = cx.update(|cx| loaded_note(shell.read(cx), cx));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("up", cx);
        window.press("enter", cx);
    })
    .expect("open selected note");
    cx.run_until_parked();

    let (path, content) = cx.update(|cx| loaded_note(shell.read(cx), cx));
    assert_eq!(path, "folder/beta.md");
    assert_eq!(content.text, "Beta body\n");
    assert_ne!(content.hash, first.1.hash);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert!(window.try_find("note-editor").is_some());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("2 words"), "status was {status:?}");
        assert_eq!(
            window.find("status-chars").label(),
            Some("10 chars"),
            "the char count follows the switched note"
        );
    })
    .expect("render switched note");
}

#[gpui_kit::test]
fn a_failed_note_read_offers_retry_until_the_file_is_back(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let original = fs::read_to_string(temp.path().join("alpha.md")).expect("read note");
    fs::remove_file(temp.path().join("alpha.md")).expect("delete note");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("open the missing note");
    cx.run_until_parked();

    // Still missing: Retry shows the error again, it does not do nothing.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-error-retry", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-error").is_some());
    })
    .expect("retry while missing");

    fs::write(temp.path().join("alpha.md"), original).expect("restore note");
    cx.update_window(handle, |_, window, cx| {
        window.click("note-error-retry", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-error").is_none());
        assert!(window.try_find("note-editor").is_some());
    })
    .expect("retry after restore");
}

#[gpui_kit::test]
fn deleted_note_shows_an_error_and_stays_usable(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    fs::remove_file(temp.path().join("alpha.md")).expect("delete note");

    // Closing the tab and opening the stale row reports the missing file.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
        window.click("note-0", cx);
    })
    .expect("reopen deleted note");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        let error = window.find("note-error");
        let error = error.label().expect("error label");
        assert!(error.contains("read note"), "error was {error:?}");
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("sidebar").is_some());

        // The app still responds; opening the next note recovers.
        window.click("note-1", cx);
    })
    .expect("render deleted note error");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        assert!(window.try_find("note-error").is_none());
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert!(window.try_find("note-editor").is_some());
        let (_, content) = loaded_note(shell.read(cx), cx);
        assert_eq!(content.text, "Beta body\n");
    })
    .expect("recover from deleted note");
}

#[test]
fn preview_body_hides_only_a_closed_leading_block() {
    assert_eq!(
        preview_body("---\ntitle: Hidden\n---\n\n# Body\n"),
        "\n# Body\n"
    );
    assert_eq!(
        preview_body("---\r\ntitle: Hidden\r\n---\r\n# Body\r\n"),
        "# Body\r\n"
    );
    assert_eq!(
        preview_body("---\ntitle: Hidden\n\n# Body\n"),
        "---\ntitle: Hidden\n\n# Body\n"
    );
    assert_eq!(preview_body("# Body\n\n---\n"), "# Body\n\n---\n");
    assert_eq!(preview_body("plain"), "plain");
}

#[gpui_kit::test]
fn editing_then_ctrl_s_writes_the_exact_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean start");

    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(tab_dirty(window, shell.read(cx), cx));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("unsaved"), "status was {status:?}");
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        window.press("ctrl-s", cx);
    })
    .expect("save note");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(!status.contains("unsaved"), "status was {status:?}");
    })
    .expect("clean after save");
    let (_, content) = cx.update(|cx| loaded_note(shell.read(cx), cx));
    assert_eq!(
        content,
        Vault::open(temp.path())
            .expect("open fixture")
            .read_note("alpha.md")
            .expect("read saved note")
    );
}

#[gpui_kit::test]
fn external_change_refuses_save_and_reload_takes_the_disk_version(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    write(&temp.path().join("alpha.md"), "changed elsewhere\n");

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("refused save");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("disk note"),
        "changed elsewhere\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_some());
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(
            editor_value(shell.read(cx), cx),
            "# Alpha\n\n- one\n- two!",
            "the user buffer must survive the refusal"
        );
        // The bar's buttons are palette commands too, so no pointer is needed.
        let commands = shell.read(cx).command_list();
        assert!(
            commands
                .iter()
                .any(|(_, id)| *id == CommandId::ReloadFromDisk)
        );
        assert!(
            commands
                .iter()
                .any(|(_, id)| *id == CommandId::OverwriteDisk)
        );
    })
    .expect("conflict shown");

    cx.update_window(handle, |_, window, cx| window.click("note-reload", cx))
        .expect("reload");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "changed elsewhere\n");
    })
    .expect("disk version loaded");
}

#[gpui_kit::test]
fn explicit_overwrite_replaces_the_newer_disk_version(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    write(&temp.path().join("alpha.md"), "changed elsewhere\n");

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("refused save");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.click("note-overwrite", cx))
        .expect("overwrite");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read written note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("conflict resolved");
}

#[gpui_kit::test]
fn switching_with_unsaved_text_prompts_and_saves(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
    })
    .expect("open target");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(active_path(shell.read(cx)).as_deref(), Some("alpha.md"));
        assert!(window.try_find("replace-prompt").is_some());
        assert_eq!(
            window.find("replace-prompt").label(),
            Some("Save changes to alpha.md before opening folder/beta.md?")
        );
        assert_eq!(shell.read(cx).note_count(), 1);
        window.click("replace-save", cx);
    })
    .expect("prompt then save");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("saved alpha"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert!(window.try_find("replace-prompt").is_none());
        assert_eq!(window.find("note-1").selected(), Some(true));
        assert_eq!(shell.read(cx).note_count(), 1);
    })
    .expect("replaced after save");
}

// Read-only directories are a unix permission bit; Windows ignores `set_mode`.
#[cfg(unix)]
#[gpui_kit::test]
fn failed_save_keeps_the_buffer_and_dirty_state(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt;

    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    append_to_editor(handle, "!", cx);
    let dir = temp.path().to_path_buf();
    let permissions = fs::metadata(&dir).expect("vault metadata").permissions();
    let mut readonly = permissions.clone();
    readonly.set_mode(0o555);
    fs::set_permissions(&dir, readonly).expect("make vault read-only");

    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("failed save");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let message = window.find("note-message");
        let message = message.label().expect("save error");
        assert!(message.contains("write note"), "message was {message:?}");
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("save error shown");

    fs::set_permissions(&dir, permissions).expect("restore vault permissions");
    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("retry save");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert!(window.try_find("note-message").is_none());
    })
    .expect("clean after retry");
}

#[gpui_kit::test]
fn f5_switches_modes_without_losing_the_buffer_or_dirty_state(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-editor").is_some());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));

        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        assert!(window.try_find("note-editor").is_none());
        assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");

        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-editor").is_some());
        assert!(window.try_find("note-preview").is_none());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        assert!(tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("toggle modes");
}

#[gpui_kit::test]
fn source_mode_toggles_the_same_buffer_and_f5_returns_to_it(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    set_caret(&shell, 21, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));

        window.press("ctrl-shift-m", cx);
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(SOURCE_MODE));
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
        assert!(tab_dirty(window, shell.read(cx), cx));

        // Source is the same buffer: typing continues at the same caret.
        window.input("?", cx);
        assert_eq!(
            editor_value(shell.read(cx), cx),
            "# Alpha\n\n- one\n- two!?"
        );
        assert_eq!(active_editor(shell.read(cx)).read(cx).cursor(), 22);

        // Reading returns to the previous editing mode, not to Live.
        window.press("f5", cx);
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
        window.press("f5", cx);
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(SOURCE_MODE));

        // Undo survives the mode switches.
        window.press("ctrl-z", cx);
        window.render_frame(cx);
        assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
    })
    .expect("source mode");
}

#[gpui_kit::test]
fn a_live_task_checkbox_dirties_the_buffer_and_saves_on_request(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("tasks.md"), "- [ ] first task\n");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        // The painted checkbox sits at the left of the first line inside the
        // readable column.
        window.click_at("note-editor-column", point(px(38.), px(32.)), cx);
        window.render_frame(cx);
        assert_eq!(editor_value(shell.read(cx), cx), "- [x] first task\n");
        assert!(tab_dirty(window, shell.read(cx), cx));
    })
    .expect("toggle the checkbox");

    assert_eq!(
        fs::read_to_string(temp.path().join("tasks.md")).expect("task file"),
        "- [ ] first task\n",
        "a checkbox click must not write the file"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-s", cx);
    })
    .expect("save the checked task");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("tasks.md")).expect("task file"),
        "- [x] first task\n"
    );
}

#[gpui_kit::test]
fn preview_refuses_a_note_over_the_line_limit(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("long.md"),
        &"- item\n".repeat(PREVIEW_MAX_LINES + 1),
    );
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        window.render_frame(cx);

        assert!(window.try_find("note-preview").is_none());
        assert!(window.try_find("note-editor").is_some());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        let message = window.find("note-message");
        let message = message.label().expect("message");
        assert!(
            message.contains("Reading view is limited"),
            "unexpected message: {message:?}"
        );
    })
    .expect("refused preview");
}

#[gpui_kit::test]
fn a_preview_that_reloads_over_the_line_limit_returns_to_raw(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());

        let text = "- item\n".repeat(PREVIEW_MAX_LINES + 1);
        fs::write(temp.path().join("alpha.md"), &text).expect("write long note");
        let content = Vault::open(temp.path())
            .expect("reopen vault")
            .read_note("alpha.md")
            .expect("read long note");
        shell.update(cx, |shell, cx| {
            let tab = shell.note_at_mut_opt(0).expect("first tab");
            assert!(tab.preview);
            tab.set_loaded(Ok(content), window, cx);
        });

        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_none());
        assert!(window.try_find("note-editor").is_some());
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        let message = window.find("note-message");
        assert!(
            message
                .label()
                .is_some_and(|message| message.contains("Reading view is limited")),
            "preview was not refused after reload"
        );
    })
    .expect("reload over the limit");
}

#[gpui_kit::test]
fn preview_follows_unsaved_buffer_edits(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| window.press("f5", cx))
        .expect("enter preview");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("two!")),
            "preview did not show the dirty buffer: {texts:?}"
        );

        window.press("f5", cx);
        window.input("?", cx);
        window.press("f5", cx);
    })
    .expect("edit then preview");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("two!?")),
            "preview did not follow the next edit: {texts:?}"
        );
    })
    .expect("preview follows the buffer");
}

#[gpui_kit::test]
fn preview_hides_the_yaml_frontmatter_envelope(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(
        &temp.path().join("note.md"),
        "---\ntitle: Hidden\n---\n\n# Body\n\nVisible text\n",
    );
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.press("f5", cx);
        window.render_frame(cx);
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("Visible text")),
            "preview lost the body: {texts:?}"
        );
        assert!(
            !texts.iter().any(|text| text.contains("title: Hidden")),
            "preview rendered the frontmatter: {texts:?}"
        );
    })
    .expect("preview without frontmatter");
}

#[gpui_kit::test]
fn saving_from_preview_writes_the_buffer_and_still_refuses_external_changes(
    cx: &mut TestAppContext,
) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.press("f5", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        window.press("ctrl-s", cx);
    })
    .expect("save from preview");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean preview after save");

    write(&temp.path().join("alpha.md"), "changed elsewhere\n");
    cx.update_window(handle, |_, window, cx| {
        window.press("f5", cx);
        window.input("?", cx);
        window.press("f5", cx);
        window.render_frame(cx);
        window.press("ctrl-s", cx);
    })
    .expect("refused save from preview");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("disk note"),
        "changed elsewhere\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-preview").is_some());
        assert!(window.try_find("note-conflict").is_some());
        assert!(tab_dirty(window, shell.read(cx), cx));
        window.click("note-reload", cx);
    })
    .expect("reload from preview");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(!tab_dirty(window, shell.read(cx), cx));
        assert_eq!(editor_value(shell.read(cx), cx), "changed elsewhere\n");
        let texts = painted_text(window);
        assert!(
            texts.iter().any(|text| text.contains("changed elsewhere")),
            "preview did not take the disk version: {texts:?}"
        );
    })
    .expect("reloaded preview");
}

#[test]
fn preview_helpers_use_the_note_frontmatter_split_and_count_the_body() {
    // app-core sees a BOM'd block as frontmatter, so the preview must hide it too.
    let bom = "\u{feff}---\ntitle: Hidden\n---\n\n# Body\n";
    assert_eq!(preview_body(bom), "\n# Body\n");
    // Only rendered body lines count, not the envelope the preview strips.
    assert_eq!(preview_line_count("---\na: 1\n\nb: 2\n---\n\n# Body\n"), 1);
    // `...` does not close frontmatter anywhere else in the app; the preview agrees.
    assert_eq!(
        preview_body("---\ntitle: Hidden\n...\n# Body\n"),
        "---\ntitle: Hidden\n...\n# Body\n"
    );
}

#[gpui_kit::test]
fn reload_returns_focus_to_the_rebuilt_editor(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    write(&temp.path().join("alpha.md"), "changed elsewhere\n");
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-s", cx);
    })
    .expect("save over the external change");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_some());
        window.click("note-reload", cx);
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_none());
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "reload must return focus to the rebuilt editor"
        );
    })
    .expect("reload keeps focus");
}

#[gpui_kit::test]
fn pending_caret_matches_the_edited_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("focus the editor");
    set_caret(&shell, 0, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input("ZZ ", cx);
    })
    .expect("edit before the saved match");

    let text = cx.update(|cx| editor_value(shell.read(cx), cx));
    let expected = text.find("Alpha").expect("match in the edited buffer");
    assert_eq!(expected, 5, "the unsaved prefix moved the match");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.pending_caret = Some(("alpha.md".to_owned(), "Alpha".to_owned()));
            assert!(shell.apply_pending_caret(window, cx));
        });
    })
    .expect("apply the pending caret");

    let selected = cx.update(|cx| active_editor(shell.read(cx)).read(cx).cursor());
    assert_eq!(selected, expected);
}

#[gpui_kit::test]
fn a_same_length_edit_still_marks_the_tab_and_status_unsaved(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("focus the editor");
    set_caret(&shell, 0, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Delete then type: the buffer keeps the saved length but not its text.
        window.press("delete", cx);
        window.input("X", cx);
    })
    .expect("replace one character");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let value = editor_value(shell.read(cx), cx);
        assert!(tab_dirty(window, shell.read(cx), cx), "value was {value:?}");
        let status = window
            .find("status-vault")
            .label()
            .expect("status label")
            .to_owned();
        assert!(status.contains("unsaved"), "status was {status:?}");
    })
    .expect("same-length edit");
}

#[gpui_kit::test]
fn an_external_write_refuses_an_over_limit_preview_and_clears_conflict(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let text = "line\n".repeat(PREVIEW_MAX_LINES + 1);
    let hash = blake3::hash(text.as_bytes());

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            {
                let tab = shell.active_tab_mut().expect("active tab");
                tab.preview = true;
                tab.conflict = true;
            }
            shell.apply_tab_text(
                "alpha.md",
                NoteContent {
                    text: text.clone(),
                    hash,
                },
                window,
                cx,
            );
            let tab = shell.active_tab().expect("active tab");
            assert!(!tab.preview, "the over-limit preview returns to raw");
            assert!(!tab.conflict, "the applied bytes resolve the conflict");
        });
        window.render_frame(cx);
        assert_eq!(window.find("note-mode").label(), Some(LIVE_MODE));
        let message = window
            .find("note-message")
            .label()
            .expect("limit message")
            .to_owned();
        assert!(message.contains("Reading view is limited"), "{message:?}");
    })
    .expect("external write");
}

#[gpui_kit::test]
fn typing_during_a_save_stays_dirty(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    // The save snapshots "…two!"; the next key lands before the write completes.
    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("start the save");
    append_to_editor(handle, "?", cx);
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("saved note"),
        "# Alpha\n\n- one\n- two!"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(editor_value(shell.read(cx), cx).ends_with('?'));
        assert!(
            tab_dirty(window, shell.read(cx), cx),
            "the later key is unsaved"
        );
    })
    .expect("typed text kept");
}

#[gpui_kit::test]
fn a_change_during_a_save_conflicts_instead_of_overwriting(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("start the save");
    // Lands before the background guard read runs.
    write(&temp.path().join("alpha.md"), "changed elsewhere\n");
    cx.run_until_parked();

    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("note"),
        "changed elsewhere\n"
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("note-conflict").is_some());
    })
    .expect("conflict shown");
}

#[gpui_kit::test]
fn pasting_an_image_saves_an_attachment_and_embeds_it(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "", cx);
    cx.update(|cx| {
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_image(
            &gpui_kit::Image::from_bytes(
                gpui_kit::ImageFormat::Png,
                crate::shell::images::TINY_PNG.to_vec(),
            ),
        ))
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-v", cx);
    })
    .expect("paste");
    cx.run_until_parked();

    let saved: Vec<_> = fs::read_dir(temp.path().join("attachments"))
        .expect("attachments folder")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(saved.len(), 1, "{saved:?}");
    assert!(saved[0].starts_with("pasted-") && saved[0].ends_with(".png"));
    assert_eq!(
        fs::read(temp.path().join("attachments").join(&saved[0])).expect("bytes"),
        crate::shell::images::TINY_PNG
    );
    let text = cx.update(|cx| editor_value(shell.read(cx), cx));
    assert!(
        text.contains(&format!("![](attachments/{})", saved[0])),
        "{text:?}"
    );
}

#[gpui_kit::test]
fn find_in_note_steps_through_matches_and_closes(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-f", cx);
        window.input("o", cx);
        window.render_frame(cx);
    })
    .expect("type a query");
    cx.run_until_parked();
    // "# Alpha\n\n- one\n- two": the caret jumps to the first match after it.
    let caret = |cx: &mut TestAppContext| {
        shell.read_with(cx, |shell, cx| active_editor(shell).read(cx).cursor())
    };
    assert_eq!(caret(cx), 11);

    cx.update_window(handle, |_, window, cx| {
        assert_eq!(window.find("find-count").label(), Some("1 of 2"));
        window.press("enter", cx);
    })
    .expect("next match");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("find-count").label(), Some("2 of 2"));
    })
    .expect("count follows");
    assert_eq!(caret(cx), 19);

    cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
    })
    .expect("wrap");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("find-bar").is_none(),
            "Escape closes the bar"
        );
    })
    .expect("wrap and close");
    assert_eq!(caret(cx), 11, "Enter wraps to the first match");
    shell.read_with(cx, |shell, _| assert!(shell.find.is_none()));
}

#[gpui_kit::test]
fn typing_a_wikilink_offers_notes_and_enter_writes_the_link(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    append_to_editor(handle, "\nSee [[be", cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(("link-option", 0usize)).label(), Some("beta"));
        window.press("enter", cx);
    })
    .expect("accept the link");
    cx.run_until_parked();
    let text = shell.read_with(cx, editor_value);
    assert!(text.ends_with("See [[beta]]"), "{text:?}");

    // Escape leaves the typed text and keeps the list shut for that `[[`.
    append_to_editor(handle, " [[al", cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.input("p", cx);
        window.render_frame(cx);
        assert!(window.try_find("link-complete").is_none());
    })
    .expect("dismiss the list");
    let text = shell.read_with(cx, editor_value);
    assert!(text.ends_with("See [[beta]]\n [[alp"), "{text:?}");
}
