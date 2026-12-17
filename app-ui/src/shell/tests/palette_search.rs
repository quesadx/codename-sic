use super::*;

#[gpui_kit::test]
fn palette_ranks_hme_and_enter_selects_the_note(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-1", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));

        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_some());
        window.input("hme", cx);
    })
    .expect("type query");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Home.md", "ahme.md"]);
    })
    .expect("rank notes");

    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("confirm note");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("palette").is_none());
        assert_eq!(window.find("note-0").selected(), Some(true));
        assert_eq!(window.find("note-1").selected(), Some(false));
    })
    .expect("selected note");
}

#[gpui_kit::test]
fn quick_switcher_caps_its_rows_without_stopping_search(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    for ix in 0..120 {
        write(&temp.path().join(format!("note-{ix:03}.md")), "body");
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Notes, window, cx)
        });
    })
    .expect("open palette");
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert_eq!(ranked.len(), PALETTE_ROWS, "open shows a bounded slice");

    cx.update(|cx| shell.update(cx, |shell, cx| shell.rank_notes("119", cx)));
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert_eq!(ranked, ["note-119.md"], "ranking still sees every note");
}

#[gpui_kit::test]
fn keymap_override_replaces_the_default_and_dispatches(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let keymap = Keymap {
        bindings: [(
            "palette::OpenNotes".to_owned(),
            vec![
                "ctrl-o".to_owned(),
                "ctrl-shift-o".to_owned(),
                "f6".to_owned(),
            ],
        )]
        .into_iter()
        .collect(),
    };
    let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_none());

        window.press("ctrl-o", cx);
        assert!(window.try_find("palette").is_some());
        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());

        window.press("ctrl-shift-o", cx);
        assert!(window.try_find("palette").is_some());
        window.press("escape", cx);

        window.press("f6", cx);
        assert!(window.try_find("palette").is_some());
    })
    .expect("custom note switcher keys");
}

#[gpui_kit::test]
fn save_keymap_override_dispatches_instead_of_ctrl_s(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let keymap = Keymap {
        bindings: [("note::SaveNote".to_owned(), vec!["ctrl-shift-s".to_owned()])]
            .into_iter()
            .collect(),
    };
    let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
        .expect("old save key");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("unsaved note"),
        "# Alpha\n\n- one\n- two"
    );

    cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-s", cx))
        .expect("custom save key");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("saved note"),
        "# Alpha\n\n- one\n- two!"
    );
}

#[gpui_kit::test]
fn unknown_actions_and_keys_leave_defaults_working(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let keymap = Keymap {
        bindings: [
            ("future::Action".to_owned(), vec!["ctrl-o".to_owned()]),
            (
                "palette::OpenNotes".to_owned(),
                vec!["ctrl-banana".to_owned()],
            ),
        ]
        .into_iter()
        .collect(),
    };
    let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-o", cx);
        assert!(window.try_find("palette").is_none());
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_some());
    })
    .expect("invalid entries fall back to defaults");
}

#[gpui_kit::test]
fn empty_binding_array_disables_an_action(cx: &mut TestAppContext) {
    let keymap = Keymap {
        bindings: [("palette::OpenNotes".to_owned(), Vec::new())]
            .into_iter()
            .collect(),
    };
    let (handle, _) = open_shell_with_keymap(None, &keymap, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_none());
    })
    .expect("empty override disables the action");
}

#[gpui_kit::test]
fn escape_closes_the_palette_before_clearing_the_query(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        window.input("hme", cx);
        assert!(window.try_find("palette").is_some());

        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());

        // Focus returns to the shell, so sidebar keys work again.
        window.press("down", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));
    })
    .expect("escape closes palette");
}

#[gpui_kit::test]
fn palette_cancel_returns_focus_to_the_editor_that_opened_it(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "the editor starts focused"
        );
        window.press("ctrl-p", cx);
        assert!(window.try_find("palette").is_some());
        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "closing the switcher must return focus to the editor"
        );
        window.input("x", cx);
    })
    .expect("focus returns to the editor");
    cx.run_until_parked();

    assert!(
        cx.update(|cx| editor_value(shell.read(cx), cx))
            .contains('x'),
        "typing after cancel must reach the buffer"
    );
}

#[gpui_kit::test]
fn command_palette_reloads_notes(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        assert_eq!(
            command_rows(window),
            [
                "Go to note",
                "Go to home",
                "Search notes",
                "New note",
                "New drawing",
                "New folder",
                "New calendar event",
                "Go to calendar",
                "Go to garden",
                "Toggle backlinks, outline and events",
                // The palette shows the rows that fit; later commands follow.
                "Open in new tab"
            ]
        );
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("reload", window, cx));
            }
        });
        window.render_frame(cx);
    })
    .expect("command palette");

    write(&temp.path().join("added.md"), "added");

    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("run reload");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("palette").is_none());
        let status = window.find("status-vault");
        let status = status.label().expect("status label");
        assert!(status.contains("4 notes"), "status was {status:?}");
    })
    .expect("reloaded notes");
}

#[gpui_kit::test]
fn command_palette_switches_mode_and_quits(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("new note", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open new note");
    cx.run_until_parked();

    let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
    assert_eq!(mode, Some(PaletteMode::NewNote));

    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("go to note", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("switch to note mode");
    cx.run_until_parked();

    let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
    assert_eq!(mode, Some(PaletteMode::Notes));

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("quit", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("run quit");
    cx.run_until_parked();

    cx.update(|cx| assert!(shell.read(cx).palette.is_none()));
}

#[gpui_kit::test]
fn search_finds_body_hits_and_rebuilds_a_missing_index(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    assert!(!index.exists());
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index.clone(), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
        assert!(window.try_find("palette").is_some());
    })
    .expect("open search");
    settle_search(cx);
    assert!(index.exists(), "opening search rebuilt the missing index");

    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("type query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Alpha"]);
        let status = window.find("search-status");
        assert_eq!(status.label(), Some("1 match"));
        let row = window.find("search-hit-0");
        let row = row.label().expect("search row");
        assert!(row.contains("alpha.md"), "row: {row:?}");
        assert!(row.contains("[needle]"), "row: {row:?}");

        // Escape closes the overlay and returns focus to the shell.
        window.press("escape", cx);
        assert!(window.try_find("palette").is_none());
        window.press("up", cx);
        assert_eq!(window.find("note-1").selected(), Some(true));

        // A title-only match is found too.
        window.press("ctrl-shift-f", cx);
    })
    .expect("search results");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("Beta", cx))
        .expect("title query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Beta"]);
        assert_eq!(window.find("search-status").label(), Some("1 match"));
    })
    .expect("title match");
}

#[gpui_kit::test]
fn search_enter_opens_the_note_at_the_first_match(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let alpha = temp.path().join("alpha.md");
    let before = fs::read_to_string(&alpha).expect("alpha");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();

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
        let (path, content) = loaded_note(shell, cx);
        let editor = active_editor(shell);
        (path, content.text, editor.read(cx).cursor())
    });
    assert_eq!(path, "alpha.md");
    let expected = text.find("needle").expect("needle offset");
    assert_eq!(selected, expected);
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), before);

    // A hit in another note arrives after its background read.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search again");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("another", cx))
        .expect("type second query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("enter", cx))
        .expect("open second hit");
    cx.run_until_parked();

    let (path, text, selected) = cx.update(|cx| {
        let shell = shell.read(cx);
        let (path, content) = loaded_note(shell, cx);
        let editor = active_editor(shell);
        (path, content.text, editor.read(cx).cursor())
    });
    assert_eq!(path, "folder/beta.md");
    let expected = text.find("another").expect("another offset");
    assert_eq!(selected, expected);
}

#[gpui_kit::test]
fn search_empty_query_clears_and_no_matches_is_reported(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("search-empty").label(),
            Some("Type to search notes")
        );
        window.input("needle", cx);
    })
    .expect("type query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Alpha"]);
        for _ in 0.."needle".len() {
            window.press("backspace", cx);
        }
    })
    .expect("clear query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(command_rows(window).is_empty());
        assert!(window.try_find("search-status").is_none());
        assert_eq!(
            window.find("search-empty").label(),
            Some("Type to search notes")
        );
        window.input("zzzz", cx);
    })
    .expect("no-match query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(command_rows(window).is_empty());
        assert!(window.try_find("search-status").is_none());
        assert_eq!(
            window.find("search-empty").label(),
            Some("No results found.")
        );
    })
    .expect("no matches");
}

#[gpui_kit::test]
fn reload_notes_refreshes_the_search_index(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    // Build the index once, then leave search.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.press("escape", cx))
        .expect("close search");

    // A note added after the index was built is invisible until reload.
    write(&temp.path().join("fresh.md"), "# Fresh\n\nkumquat\n");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("reload", window, cx));
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("reload notes");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-f", cx))
        .expect("reopen search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("kumquat", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Fresh"]);
    })
    .expect("refreshed index");
}

#[gpui_kit::test]
fn stale_search_result_cannot_replace_a_newer_query(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
        shell.update(cx, |shell, cx| {
            let hit = |path: &str, title: &str| SearchHit {
                path: path.to_owned(),
                title: title.to_owned(),
                snippet: title.to_owned(),
            };
            shell.search_load_id = 2;
            shell.apply_search(1, Ok(vec![hit("alpha.md", "stale")]), cx);
            let palette = shell.palette.as_ref().expect("search palette");
            assert!(palette.hits.is_empty(), "stale result must be dropped");

            shell.apply_search(2, Ok(vec![hit("folder/beta.md", "fresh")]), cx);
            let palette = shell.palette.as_ref().expect("search palette");
            assert_eq!(palette.hits.len(), 1);
            assert_eq!(palette.hits[0].title, "fresh");
        });
    })
    .expect("stale search guard");
}

#[gpui_kit::test]
fn search_enter_prompts_before_replacing_a_dirty_buffer(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let index = temp.path().join("index.sqlite3");
    let alpha = temp.path().join("alpha.md");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    append_to_editor(handle, "dirty", cx);
    let on_disk = fs::read_to_string(&alpha).expect("alpha");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("another", cx))
        .expect("type query");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Beta"]);
        window.press("enter", cx);
    })
    .expect("open hit");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("replace-prompt").is_some());
    })
    .expect("replace prompt");
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(loaded_note(shell, cx).0, "alpha.md");
        assert!(shell.pending_replace.is_some());
        assert!(shell.palette.is_none());
    });
    assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("replace-discard", cx);
    })
    .expect("discard and open the hit");
    cx.run_until_parked();

    let (path, text, selected) = cx.update(|cx| {
        let shell = shell.read(cx);
        let (path, content) = loaded_note(shell, cx);
        let editor = active_editor(shell);
        (path, content.text, editor.read(cx).cursor())
    });
    assert_eq!(path, "folder/beta.md");
    let expected = text.find("another").expect("another offset");
    assert_eq!(selected, expected);
}

#[gpui_kit::test]
fn quick_switcher_enter_opens_a_clean_buffer(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-p", cx);
        window.input("beta", cx);
    })
    .expect("type the switcher query");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open beta from the switcher");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            active_path(shell.read(cx)).as_deref(),
            Some("folder/beta.md")
        );
        assert_eq!(editor_value(shell.read(cx), cx), "Beta body\n");
        assert!(!tab_dirty(window, shell.read(cx), cx));
    })
    .expect("clean opened buffer");
}

#[gpui_kit::test]
fn a_new_search_query_drops_the_older_hits_before_enter(cx: &mut TestAppContext) {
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
    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("first query");
    settle_search(cx);
    let before = cx.update(|cx| active_path(shell.read(cx)));
    assert_eq!(
        cx.update(|cx| shell
            .read(cx)
            .palette
            .as_ref()
            .map(|palette| palette.hits.len())),
        Some(1),
        "the first query finds a hit"
    );

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("another", window, cx));
            }
        });
    })
    .expect("second query");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            command_rows(window).is_empty(),
            "old hits must not stay confirmable under the new query"
        );
        assert_eq!(window.find("search-empty").label(), Some("Searching…"));
        window.press("enter", cx);
    })
    .expect("confirm before the new results arrive");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| active_path(shell.read(cx))),
        before,
        "enter on the empty waiting list must not open the old hit"
    );
    assert!(
        cx.update(|cx| shell.read(cx).palette.is_some()),
        "enter on the empty waiting list keeps the palette"
    );

    settle_search(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Beta"]);
        let snippet = shell
            .read(cx)
            .palette
            .as_ref()
            .and_then(|palette| palette.hits.first().map(|hit| hit.snippet.clone()))
            .expect("hit snippet");
        assert!(
            !snippet.contains('\n'),
            "snippets are joined once: {snippet:?}"
        );
    })
    .expect("new results");
}

#[gpui_kit::test]
fn a_search_result_from_a_closed_palette_does_not_populate_the_next_one(cx: &mut TestAppContext) {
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

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.run_search("needle", window, cx));
        shell.update(cx, |shell, cx| shell.close_palette(window, cx));
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Search, window, cx)
        });
    })
    .expect("reopen search before the query settles");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            command_rows(window).is_empty(),
            "the previous palette's hits must be discarded"
        );
        assert_eq!(
            window.find("search-empty").label(),
            Some("Type to search notes")
        );
    })
    .expect("fresh palette");
}

#[gpui_kit::test]
fn search_without_an_index_reports_the_error_instead_of_indexing_forever(cx: &mut TestAppContext) {
    let temp = search_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    cx.update_window(handle, |_, window, cx| window.input("needle", cx))
        .expect("query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("search-empty").label(),
            Some("Search is unavailable: no index path."),
            "a missing index path is an error, not an endless indexing notice"
        );
    })
    .expect("error message");
}

#[gpui_kit::test]
fn a_failed_note_open_from_the_palette_keeps_focus_on_the_shell(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            active_editor(shell.read(cx))
                .read(cx)
                .focus_handle(cx)
                .is_focused(window),
            "the editor starts focused"
        );
        fs::remove_file(temp.path().join("zeta.md")).expect("remove the note after scanning");
        window.press("ctrl-p", cx);
    })
    .expect("open the palette from the editor");

    cx.update_window(handle, |_, window, cx| window.input("zeta", cx))
        .expect("type the missing note");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| shell
            .read(cx)
            .palette
            .as_ref()
            .map(|palette| palette.ranked.clone())),
        Some(vec!["zeta.md".to_owned()]),
        "the query ranks the missing note first"
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("open a note that is gone");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("note-error").is_some(),
            "the failed read is shown in the content pane"
        );
        assert!(
            shell.read(cx).focus.is_focused(window),
            "keys must not keep going to the hidden buffer the failed note replaced"
        );
    })
    .expect("error state");
}

#[gpui_kit::test]
fn the_quick_switcher_skips_calendar_and_ksic(cx: &mut TestAppContext) {
    let temp = plumbing_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_palette(PaletteMode::Notes, window, cx)
        });
    })
    .expect("open the quick switcher");
    cx.update(|cx| shell.update(cx, |shell, cx| shell.rank_notes("stray", cx)));
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert!(
        ranked.iter().all(|path| !path.contains("stray")),
        "{ranked:?}"
    );
    cx.update(|cx| shell.update(cx, |shell, cx| shell.rank_notes("state", cx)));
    let ranked = cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .ranked
            .clone()
    });
    assert!(
        ranked.iter().all(|path| !path.starts_with(".ksic")),
        "{ranked:?}"
    );
}

#[gpui_kit::test]
fn search_never_finds_calendar_or_ksic_notes(cx: &mut TestAppContext) {
    let temp = plumbing_fixture();
    let index = temp.path().join("index.sqlite3");
    let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-f", cx);
    })
    .expect("open search");
    settle_search(cx);
    cx.update_window(handle, |_, window, cx| window.input("plumbingneedle", cx))
        .expect("type query");
    settle_search(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(command_rows(window).is_empty());
        assert_eq!(
            window.find("search-empty").label(),
            Some("No results found.")
        );
    })
    .expect("no hits from plumbing");
}
