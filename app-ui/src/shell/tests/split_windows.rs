//! Split view and multi-window tab drag (M48-001).

use super::*;

fn open_two_note_tabs(cx: &mut TestAppContext) -> (TempDir, AnyWindowHandle, Entity<Shell>) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open zeta");
    cx.run_until_parked();
    (temp, handle, shell)
}

#[gpui_kit::test]
fn dragging_a_tab_to_the_right_creates_a_split_pane(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_two_note_tabs(cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window
            .within("tab-strip")
            .find_by_label("zeta.md")
            .bounds()
            .center();
        let content = window.find("content-panes").bounds();
        let to = point(content.right() - px(24.), content.center().y);
        window.drag(from, to, cx);
        window.render_frame(cx);
    })
    .expect("drag into split");

    cx.update(|cx| {
        let shell = shell.read(cx);
        let split = shell.split.expect("split pane");
        assert_eq!(split.side, SplitSide::Right);
        assert_eq!(split.tab, 1);
        assert!(shell.is_split_tab(1));
        assert_eq!(shell.selected, Some(0));
    });

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pane-split").is_some());
        assert!(window.try_find("split-tab-strip").is_some());
        assert!(window.try_find("split-tab-close").is_some());
        assert_eq!(window.find_all("note-editor").len(), 2);
    })
    .expect("render split");
}

#[gpui_kit::test]
fn split_state_is_saved_and_restored(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.split_tab(1, SplitSide::Left, window, cx));
        });
    })
    .expect("split left");
    cx.run_until_parked();
    let workspace = Workspace::load(temp.path());
    assert_eq!(
        workspace.split,
        Some(SplitEntry {
            tab: TabEntry::note("zeta.md"),
            side: SplitSide::Left,
        })
    );
    assert_eq!(workspace.tabs.len(), 2);
}

#[gpui_kit::test]
fn tearing_a_dirty_note_outside_the_window_opens_a_second_window(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_two_note_tabs(cx);
    // Make alpha dirty, then drag its tab outside the window.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.activate_tab(0, window, cx);
        });
    })
    .expect("focus alpha");
    cx.run_until_parked();
    append_to_editor(handle, " unsaved", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window
            .within("tab-strip")
            .find_by_label("alpha.md (unsaved)")
            .bounds()
            .center();
        let outside = point(px(-40.), from.y);
        window.drag(from, outside, cx);
        window.render_frame(cx);
    })
    .expect("drag outside");
    cx.run_until_parked();

    let windows = cx.windows();
    assert_eq!(windows.len(), 2, "a second window opens");
    let old_id = shell.entity_id();
    let new_shell = cx.update(|cx| {
        Shell::live_windows(cx)
            .into_iter()
            .find(|(_, shell)| shell.entity_id() != old_id)
            .map(|(_, shell)| shell)
            .expect("torn-off shell")
    });
    cx.update(|cx| {
        let source = shell.read(cx);
        assert_eq!(tab_paths(source), ["zeta.md"]);
        let new = new_shell.read(cx);
        assert_eq!(tab_paths(new), ["alpha.md"]);
        let note = new.active_tab().expect("moved note");
        assert!(note.dirty, "unsaved state moves with the tab");
        assert!(
            matches!(&note.body, NoteBody::Loaded { editor, .. } if editor.read(cx).text().ends_with(" unsaved"))
        );
        assert!(!new.owns_workspace, "torn-off windows do not clobber workspace.json");
    });
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("alpha"),
        "alpha",
        "tearing off never writes an unsaved buffer"
    );
}

#[gpui_kit::test]
fn dragging_between_panes_swaps_and_merges_tabs(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window
            .within("tab-strip")
            .find_by_label("zeta.md")
            .bounds()
            .center();
        let content = window.find("content-panes").bounds();
        let to = point(content.right() - px(24.), content.center().y);
        window.drag(from, to, cx);
        window.render_frame(cx);
    })
    .expect("split zeta");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(
            shell.split,
            Some(SplitPane {
                tab: 1,
                side: SplitSide::Right
            })
        );
        assert_eq!(tab_paths(shell), ["alpha.md", "zeta.md"]);
    });

    // Dropping the main tab on the existing split swaps the two tabs.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window
            .within("tab-strip")
            .find_by_label("alpha.md")
            .bounds()
            .center();
        let content = window.find("content-panes").bounds();
        let to = point(content.right() - px(24.), content.center().y);
        window.drag(from, to, cx);
        window.render_frame(cx);
    })
    .expect("swap into split");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(
            shell.split,
            Some(SplitPane {
                tab: 1,
                side: SplitSide::Right
            })
        );
        assert_eq!(tab_paths(shell), ["zeta.md", "alpha.md"]);
        assert_eq!(shell.selected, Some(0));
    });

    // The swap leaves the split pane on the figure; let it settle before grabbing it.
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();

    // Dropping the split tab on the main pane merges it back into the strip.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window
            .within("split-tab-strip")
            .find_by_label("alpha.md")
            .bounds()
            .center();
        let content = window.find("content-panes").bounds();
        let to = point(content.left() + px(24.), content.center().y);
        window.drag(from, to, cx);
        window.render_frame(cx);
    })
    .expect("merge split back");
    cx.run_until_parked();
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.split, None);
        assert_eq!(tab_paths(shell), ["zeta.md", "alpha.md"]);
        assert_eq!(shell.selected, Some(1));
    });
}

#[gpui_kit::test]
fn the_focused_split_pane_edits_and_saves_its_own_note(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-close:alpha.md", cx);
        window.render_frame(cx);
    })
    .expect("one tab left");
    cx.run_until_parked();
    // Add alpha back as a tab, then split zeta to the right.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("alpha.md".to_owned(), OpenMode::NewTab, window, cx);
            let zeta = shell.tab_index("zeta.md").expect("zeta tab");
            assert!(shell.split_tab(zeta, SplitSide::Right, window, cx));
        });
        window.render_frame(cx);
    })
    .expect("split zeta");
    cx.run_until_parked();
    cx.executor().advance_clock(motion::ENTER);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click_at("pane-split", point(px(60.), px(64.)), cx);
        window.render_frame(cx);
        assert!(shell.read(cx).focused_pane() == PaneId::Split);
        assert!(shell.read(cx).editor_focused(window, cx));
        window.input(" in split", cx);
        window.render_frame(cx);
        window.press("ctrl-s", cx);
    })
    .expect("edit split");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("zeta.md")).expect("zeta"),
        "zeta in split"
    );
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("alpha"),
        "alpha",
        "the main pane's note was untouched"
    );
}

#[gpui_kit::test]
fn a_restored_workspace_brings_back_the_split_pane(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.split_tab(1, SplitSide::Left, window, cx));
        });
    })
    .expect("split left");
    cx.run_until_parked();

    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(
            shell.split,
            Some(SplitPane {
                tab: 1,
                side: SplitSide::Left,
            })
        );
        assert_eq!(
            shell.selected,
            Some(0),
            "the split tab is not selected in the main strip"
        );
        assert_eq!(shell.active, Some(0));
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pane-split").is_some());
        assert_eq!(window.find_all("note-editor").len(), 2);
    })
    .expect("render restored split");
}

#[gpui_kit::test]
fn quitting_guards_and_saves_dirty_tabs_in_every_window(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.activate_tab(0, window, cx));
    })
    .expect("focus alpha");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-end", cx);
        window.input("!", cx);
    })
    .expect("edit alpha");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window
            .within("tab-strip")
            .find_by_label("alpha.md (unsaved)")
            .bounds()
            .center();
        window.drag(from, point(px(-40.), from.y), cx);
        window.render_frame(cx);
    })
    .expect("tear off alpha");
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 2);

    // Ctrl-Q in the source window sees the dirty tab in the torn-off window.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).quit_prompt_open);
        let label = window
            .find("quit-prompt")
            .label()
            .expect("quit question")
            .to_owned();
        assert!(label.contains("alpha.md"), "{label:?}");
        window.click("quit-cancel", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).quit_prompt_open);
    })
    .expect("cancel cross-window quit");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-q", cx);
        window.render_frame(cx);
        window.click("quit-save", cx);
        window.render_frame(cx);
    })
    .expect("save cross-window quit");
    cx.run_until_parked();
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("alpha"),
        "alpha!",
        "quit saves the dirty tab in the other window"
    );
}

#[gpui_kit::test]
fn closing_a_dirty_torn_window_asks_and_closes_only_that_window(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.activate_tab(0, window, cx));
    })
    .expect("focus alpha");
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let from = window
            .within("tab-strip")
            .find_by_label("alpha.md (unsaved)")
            .bounds()
            .center();
        window.drag(from, point(px(-40.), from.y), cx);
        window.render_frame(cx);
    })
    .expect("tear off alpha");
    cx.run_until_parked();

    let old_id = shell.entity_id();
    let (new_handle, new_shell) = cx.update(|cx| {
        Shell::live_windows(cx)
            .into_iter()
            .find(|(_, shell)| shell.entity_id() != old_id)
            .expect("torn-off window")
    });
    cx.update_window(new_handle, |_, window, cx| {
        window.render_frame(cx);
        let closed = new_shell.update(cx, |shell, cx| shell.can_close_window(window, cx));
        assert!(!closed, "a dirty window waits for the prompt");
        window.render_frame(cx);
        assert!(new_shell.read(cx).quit_prompt_open);
        assert!(window.try_find("quit-prompt").is_some());
        assert!(new_shell.read(cx).quit_closes_window);
        window.click("quit-discard", cx);
        window.render_frame(cx);
    })
    .expect("close dirty torn window");
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1, "only the torn-off window closed");
    cx.update(|cx| assert_eq!(tab_paths(shell.read(cx)), ["zeta.md"]));
    assert_eq!(
        fs::read_to_string(temp.path().join("alpha.md")).expect("alpha"),
        "alpha",
        "discard does not write"
    );
}

#[gpui_kit::test]
fn the_drop_overlay_tracks_the_side(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.tab_drop = Some(TabDrop::SplitRight);
            cx.notify();
        });
        window.render_frame(cx);
        let overlay = window.find("tab-drop-zone").bounds();
        let content = window.find("content-panes").bounds();
        assert_eq!(overlay.left(), content.center().x);
        assert_eq!(overlay.right(), content.right());
    })
    .expect("drop overlay");

    // Clearing the drop target removes the overlay.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.clear_tab_drag();
            cx.notify();
        });
        window.render_frame(cx);
        assert!(window.try_find("tab-drop-zone").is_none());
    })
    .expect("cleared overlay");
}

#[gpui_kit::test]
fn closing_the_split_tab_merges_back_and_ctrl_w_closes_the_focused_pane(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.split_tab(1, SplitSide::Right, window, cx));
        });
        window.render_frame(cx);
    })
    .expect("split zeta");
    cx.executor().advance_clock(motion::ENTER);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("split-tab-close", cx);
        window.render_frame(cx);
    })
    .expect("close split tab");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.split, None);
        assert_eq!(tab_paths(shell), ["alpha.md"]);
        assert_eq!(shell.selected, Some(0));
    });

    // Split, focus it, and ctrl-w closes the split pane's tab, not the main tab.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
            let zeta = shell.tab_index("zeta.md").expect("zeta tab");
            assert!(shell.split_tab(zeta, SplitSide::Left, window, cx));
        });
        window.render_frame(cx);
    })
    .expect("split zeta left");
    cx.executor().advance_clock(motion::ENTER);
    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-w", cx);
        window.render_frame(cx);
    })
    .expect("ctrl-w on split");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.split, None);
        assert_eq!(tab_paths(shell), ["alpha.md"]);
    });
}

#[gpui_kit::test]
fn the_split_survives_a_view_tab_and_f5_previews_only_the_focused_note(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.split_tab(1, SplitSide::Right, window, cx));
        });
        window.render_frame(cx);
        window.press("f5", cx);
        window.render_frame(cx);
    })
    .expect("preview split");
    cx.run_until_parked();
    cx.update(|cx| {
        let shell = shell.read(cx);
        let zeta = shell.tab_index("zeta.md").expect("zeta");
        assert_eq!(shell.split.map(|split| split.tab), Some(zeta));
        assert!(shell.note(zeta).is_some_and(|note| note.preview));
        let alpha = shell.tab_index("alpha.md").expect("alpha");
        assert!(shell.note(alpha).is_some_and(|note| !note.preview));
    });
}

#[gpui_kit::test]
fn tearing_off_a_pdf_keeps_its_parsed_document_and_cache(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    fs::write(temp.path().join("report.pdf"), super::pdf::sample_pdf(3)).expect("PDF fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.update(cx, |shell, cx| shell.open_file("report.pdf", window, cx)));
    })
    .expect("open PDF");
    for _ in 0..20 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("frame");
        if cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 0)) {
            break;
        }
    }
    let cache_before = cx.update(|cx| shell.read(cx).pdf.cache_bytes("report.pdf"));
    assert!(cache_before > 0, "the visible page rasterized");
    assert!(
        cx.update(|cx| shell.read(cx).tab_index_file("report.pdf").is_some()),
        "PDF tab is open"
    );

    cx.update_window(handle, |_, window, cx| {
        let index = shell
            .read(cx)
            .tab_index_file("report.pdf")
            .expect("PDF tab");
        shell.update(cx, |shell, cx| {
            shell.tear_off_tab_by_index(index, false, window, cx);
        });
    })
    .expect("tear off PDF");
    cx.run_until_parked();
    let old_id = shell.entity_id();
    let (_, new_shell) = cx.update(|cx| {
        Shell::live_windows(cx)
            .into_iter()
            .find(|(_, shell)| shell.entity_id() != old_id)
            .expect("torn-off shell")
    });
    cx.update(|cx| {
        assert_eq!(shell.read(cx).pdf.doc_count(), 0);
        let new = new_shell.read(cx);
        assert_eq!(new.pdf.page_count("report.pdf"), Some(3));
        assert_eq!(new.pdf.cache_bytes("report.pdf"), cache_before);
        assert!(new.pdf.has_image("report.pdf", 0));
    });
}

#[gpui_kit::test]
fn a_pdf_renders_in_the_split_pane(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    fs::write(temp.path().join("report.pdf"), super::pdf::sample_pdf(1)).expect("PDF fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.update(cx, |shell, cx| shell.open_file("report.pdf", window, cx)));
        let report = shell
            .read(cx)
            .tab_index_file("report.pdf")
            .expect("pdf tab");
        assert!(shell.update(cx, |shell, cx| {
            shell.split_tab(report, SplitSide::Right, window, cx)
        }));
        window.render_frame(cx);
    })
    .expect("split PDF");
    cx.run_until_parked();
    for _ in 0..20 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("frame");
        if cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 0)) {
            break;
        }
    }
    cx.update(|cx| assert!(shell.read(cx).pdf.has_image("report.pdf", 0)));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pdf-viewer").is_some());
    })
    .expect("render split PDF");
}
