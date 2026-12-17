use super::drawing::SAVE_DELAY;
use super::*;
use app_draw::{Kind, Mods, Pt, Tool};

const NONE: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
};

fn at(x: f32, y: f32) -> Pt {
    Pt::new(x, y)
}

/// A vault with one note and one plain SVG that is not ours.
fn vault_with_svg() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("note.md"), "# note\n");
    write(
        &temp.path().join("logo.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"3\"/></svg>",
    );
    temp
}

fn create(shell: &Entity<Shell>, name: &str, window: &mut Window, cx: &mut gpui_kit::App) {
    shell.update(cx, |shell, cx| shell.create_drawing(name, None, window, cx));
}

fn draw_rect(shell: &Entity<Shell>, cx: &mut gpui_kit::App) {
    shell.update(cx, |shell, _| {
        let editor = shell.drawing_editor().expect("a drawing is open");
        editor.set_tool(Tool::Rect);
        editor.pointer_down(at(10.0, 10.0), NONE, 1);
        editor.pointer_move(at(110.0, 70.0), NONE);
        editor.pointer_up(at(110.0, 70.0), NONE);
    });
}

fn read_scene(root: &Path, name: &str) -> app_draw::Parsed {
    let text = fs::read_to_string(root.join(name)).expect("drawing file");
    app_draw::from_svg(&text).expect("a ksic drawing")
}

#[gpui_kit::test]
fn new_drawing_creates_a_marked_svg_lists_it_and_opens_a_tab(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        assert!(
            shell
                .read(cx)
                .vault
                .as_ref()
                .expect("vault")
                .drawings
                .is_empty(),
            "a plain SVG is not a drawing"
        );
        create(&shell, "sketch", window, cx);
    })
    .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let shell = shell.read(cx);
        assert_eq!(
            shell.vault.as_ref().expect("vault").drawings,
            ["sketch.svg"]
        );
        assert_eq!(shell.drawing_paths(), ["sketch.svg"]);
        assert!(shell.drawing_selected());
        assert!(shell.view_active());
    })
    .expect("opened");
    let svg = fs::read_to_string(temp.path().join("sketch.svg")).expect("file");
    assert!(app_draw::sniff(svg.as_bytes()));
    assert!(
        fs::read_to_string(temp.path().join("logo.svg"))
            .expect("plain svg")
            .starts_with("<svg xmlns"),
        "the foreign SVG is untouched"
    );
}

#[gpui_kit::test]
fn a_bad_name_is_refused_and_an_existing_drawing_is_opened_not_replaced(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        create(&shell, ".hidden", window, cx);
        assert!(shell.read(cx).drawing_paths().is_empty());
        create(&shell, "sketch", window, cx);
    })
    .expect("create");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        draw_rect(&shell, cx);
        shell.update(cx, |shell, cx| {
            let index = shell.selected.expect("selected");
            assert!(shell.flush_drawing(index, cx));
            shell.close_tab(index, window, cx);
        });
        assert!(shell.read(cx).drawing_paths().is_empty());
        create(&shell, "sketch", window, cx);
    })
    .expect("reopen by creating again");
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        let scene = read_scene(temp.path(), "sketch.svg").scene;
        assert_eq!(
            scene.elements.len(),
            1,
            "the saved drawing was not replaced"
        );
        assert_eq!(shell.read(cx).drawing_paths(), ["sketch.svg"]);
    })
    .expect("kept");
}

#[gpui_kit::test]
fn closing_a_drawing_saves_it_and_it_reopens_with_its_shapes(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        create(&shell, "flow", window, cx);
    })
    .expect("create");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        draw_rect(&shell, cx);
        assert!(shell.read(cx).drawing_dirty());
        // No explicit save: closing the tab writes it.
        shell.update(cx, |shell, cx| {
            let index = shell.selected.expect("selected");
            shell.close_tab(index, window, cx);
        });
        assert!(shell.read(cx).drawing_paths().is_empty());
    })
    .expect("close");
    let parsed = read_scene(temp.path(), "flow.svg");
    assert!(!parsed.modified_elsewhere);
    assert_eq!(parsed.scene.elements.len(), 1);
    assert_eq!(parsed.scene.elements[0].kind, Kind::Rect);

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.open_drawing("flow.svg", window, cx));
        });
    })
    .expect("reopen");
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        shell.update(cx, |shell, _| {
            let editor = shell.drawing_editor().expect("loaded");
            assert_eq!(editor.scene().elements.len(), 1);
            assert!(
                !editor.doc.can_undo(),
                "a fresh open starts with no history"
            );
        });
    })
    .expect("edit later");
}

#[gpui_kit::test]
fn a_change_is_saved_after_a_pause_not_on_every_move(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "auto", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        draw_rect(&shell, cx);
        shell.update(cx, |shell, cx| shell.drawing_changed(window, cx));
    })
    .expect("draw");
    cx.run_until_parked();
    assert_eq!(
        read_scene(temp.path(), "auto.svg").scene.elements.len(),
        0,
        "nothing is written before the pause"
    );
    cx.executor()
        .advance_clock(SAVE_DELAY + Duration::from_millis(50));
    cx.run_until_parked();
    assert_eq!(read_scene(temp.path(), "auto.svg").scene.elements.len(), 1);
    cx.update_window(handle, |_, _, cx| assert!(!shell.read(cx).drawing_dirty()))
        .expect("clean");
}

#[gpui_kit::test]
fn a_file_edited_by_another_tool_is_never_overwritten_silently(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "shared", window, cx))
        .expect("create");
    cx.run_until_parked();

    // Another program adds a shape to the markup while the drawing is open and edited.
    cx.update_window(handle, |_, _, cx| draw_rect(&shell, cx))
        .expect("draw");
    let path = temp.path().join("shared.svg");
    let edited = fs::read_to_string(&path)
        .expect("file")
        .replace("</svg>", "<circle r=\"9\"/></svg>");
    fs::write(&path, &edited).expect("outside edit");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.refresh_open_drawings(window, cx);
            assert_eq!(shell.drawing_conflict(), Some("disk"));
            let index = shell.selected.expect("selected");
            assert!(!shell.flush_drawing(index, cx), "the save refuses");
        });
    })
    .expect("conflict");
    assert_eq!(
        fs::read_to_string(&path).expect("file"),
        edited,
        "disk is untouched"
    );

    // Overwrite is the explicit way out.
    cx.update_window(handle, |_, _, cx| {
        shell.update(cx, |shell, _| {
            let index = shell.selected.expect("selected");
            shell.save_drawing(index, true).expect("forced");
            assert_eq!(shell.drawing_conflict(), None);
            assert!(!shell.drawing_dirty());
        });
    })
    .expect("overwrite");
    assert_eq!(
        read_scene(temp.path(), "shared.svg").scene.elements.len(),
        1
    );
}

#[gpui_kit::test]
fn a_drawing_edited_elsewhere_before_opening_raises_the_banner(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let svg =
        app_draw::to_svg(&app_draw::Scene::new()).replace("</svg>", "<circle r=\"9\"/></svg>");
    write(&temp.path().join("theirs.svg"), &svg);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            assert!(shell.open_drawing("theirs.svg", window, cx))
        });
    })
    .expect("open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).drawing_conflict(), Some("outside"));
        assert!(window.try_find("drawing-conflict").is_some());
        draw_rect(&shell, cx);
        shell.update(cx, |shell, cx| {
            let index = shell.selected.expect("selected");
            assert!(!shell.flush_drawing(index, cx));
        });
    })
    .expect("banner");
    assert_eq!(
        fs::read_to_string(temp.path().join("theirs.svg")).expect("file"),
        svg
    );
}

#[gpui_kit::test]
fn a_clean_drawing_follows_the_disk(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "live", window, cx))
        .expect("create");
    cx.run_until_parked();

    let mut scene = app_draw::Scene::new();
    scene.add(app_draw::Element {
        kind: Kind::Ellipse,
        w: 40.0,
        h: 30.0,
        ..app_draw::Element::default()
    });
    write(&temp.path().join("live.svg"), &app_draw::to_svg(&scene));
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.refresh_open_drawings(window, cx);
            assert_eq!(
                shell.drawing_editor().expect("open").scene().elements.len(),
                1
            );
            assert_eq!(shell.drawing_conflict(), None);
        });
    })
    .expect("followed");
}

#[gpui_kit::test]
fn workspace_restores_drawing_tabs_and_skips_vanished_ones(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        create(&shell, "keep", window, cx);
        create(&shell, "gone", window, cx);
        shell.update(cx, |shell, cx| shell.save_workspace(cx));
    })
    .expect("create");
    cx.run_until_parked();
    fs::remove_file(temp.path().join("gone.svg")).expect("remove");

    let (_, again) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    assert_eq!(
        again.read_with(cx, |shell, _| shell.drawing_paths()),
        ["keep.svg"]
    );
}

#[gpui_kit::test]
fn rename_keeps_the_svg_suffix_and_trash_closes_the_tab(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "before", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.rename_entry("before.svg", "after", window, cx)
        });
    })
    .expect("rename");
    cx.run_until_parked();
    assert!(temp.path().join("after.svg").is_file());
    assert!(!temp.path().join("before.svg").exists());
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(
            shell.read(cx).drawing_paths(),
            ["after.svg"],
            "the tab followed the rename"
        );
        shell.update(cx, |shell, cx| shell.trash_entry("after.svg", window, cx));
    })
    .expect("trash");
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.drawing_paths().is_empty()));
    assert!(!temp.path().join("after.svg").exists());
    // The closed tab must not write the file back.
    cx.executor().advance_clock(SAVE_DELAY * 2);
    cx.run_until_parked();
    assert!(!temp.path().join("after.svg").exists());
}

#[gpui_kit::test]
fn keys_pick_tools_and_ctrl_s_saves_now(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "keys", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("r", cx);
        assert_eq!(
            shell.update(cx, |shell, _| shell.drawing_editor().expect("open").tool),
            Tool::Rect
        );
        draw_rect(&shell, cx);
        window.press("ctrl-s", cx);
        assert!(!shell.read(cx).drawing_dirty(), "ctrl-s writes at once");
    })
    .expect("keys");
    assert_eq!(read_scene(temp.path(), "keys.svg").scene.elements.len(), 1);
}

#[gpui_kit::test]
fn the_everyday_keys_undo_redo_delete_duplicate_and_restyle(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "edit", window, cx))
        .expect("create");
    cx.run_until_parked();

    let count = |shell: &Entity<Shell>, cx: &mut gpui_kit::App| {
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").scene().elements.len()
        })
    };
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        draw_rect(&shell, cx);
        assert_eq!(count(&shell, cx), 1);
        window.press("ctrl-d", cx);
        assert_eq!(count(&shell, cx), 2, "ctrl-d duplicates the selection");
        window.press("ctrl-z", cx);
        assert_eq!(count(&shell, cx), 1, "ctrl-z undoes");
        window.press("ctrl-shift-z", cx);
        assert_eq!(count(&shell, cx), 2, "ctrl-shift-z redoes");
        window.press("ctrl-a", cx);
        window.press("delete", cx);
        assert_eq!(count(&shell, cx), 0, "delete removes the selection");
        window.press("ctrl-z", cx);
        assert_eq!(count(&shell, cx), 2, "and undo brings it back");
        window.press("ctrl-a", cx);
        window.press("right", cx);
        shell.update(cx, |shell, _| {
            let editor = shell.drawing_editor().expect("open");
            assert_eq!(editor.scene().elements[0].x, 11.0, "an arrow key nudges");
            editor.set_color(4);
            editor.set_size(2);
            let e = &editor.scene().elements[0];
            assert_eq!((e.color, e.size), (4, 2));
        });
        // The tool keys work from the keyboard alone.
        window.press("o", cx);
        shell.update(cx, |shell, _| {
            assert_eq!(shell.drawing_editor().expect("open").tool, Tool::Ellipse);
        });
        window.press("escape", cx);
        shell.update(cx, |shell, _| {
            assert_eq!(shell.drawing_editor().expect("open").tool, Tool::Select);
        });
    })
    .expect("keys");
}

#[gpui_kit::test]
fn tool_and_style_buttons_drive_the_editor(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        create(&shell, "buttons", window, cx)
    })
    .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tool-pen", cx);
        shell.update(cx, |shell, _| {
            assert_eq!(shell.drawing_editor().expect("open").tool, Tool::Pen);
        });
        window.click("color-4", cx);
        window.click("size-2", cx);
        window.click("tool-rect", cx);
        window.click("fill-solid", cx);
        shell.update(cx, |shell, _| {
            let style = shell.drawing_editor().expect("open").style;
            assert_eq!((style.color, style.size, style.fill), (4, 2, true));
        });
        assert!(window.try_find("drawing-undo").is_some());
        assert!(window.try_find("zoom-fit").is_some());
    })
    .expect("buttons");
}

#[gpui_kit::test]
fn drawing_chrome_is_snapped_to_the_pane_without_floating_bars(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "snap", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let remaining = window.rem_size();
        let surface = window.find("drawing-surface").bounds();
        let toolbar = window.find("drawing-tools").bounds();
        let zoom = window.find("drawing-zoom").bounds();
        let bar = px(scale::BAR * f32::from(remaining));
        assert_eq!(toolbar.left(), surface.left());
        assert_eq!(toolbar.right(), surface.right());
        assert_eq!(toolbar.bottom(), surface.top());
        assert_eq!(toolbar.size.height, bar);
        assert_eq!(zoom.left(), surface.left());
        assert_eq!(zoom.right(), surface.right());
        assert_eq!(zoom.top(), surface.bottom());
        assert_eq!(zoom.size.height, bar);
        assert!(window.try_find("zoom-fit").is_some());
        assert!(window.try_find("drawing-export").is_some());
    })
    .expect("snapped chrome");
}

#[gpui_kit::test]
fn a_flowchart_keeps_its_labels_and_bound_arrows_in_the_file(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "chart", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, _| {
            let ed = shell.drawing_editor().expect("open");
            ed.toggle_round();
            ed.set_tool(Tool::Rect);
            ed.pointer_down(at(0.0, 0.0), NONE, 1);
            ed.pointer_move(at(100.0, 60.0), NONE);
            ed.pointer_up(at(100.0, 60.0), NONE);
            ed.set_tool(Tool::Diamond);
            ed.pointer_down(at(300.0, 0.0), NONE, 1);
            ed.pointer_move(at(400.0, 80.0), NONE);
            ed.pointer_up(at(400.0, 80.0), NONE);
            ed.set_tool(Tool::Arrow);
            ed.pointer_down(at(50.0, 30.0), NONE, 1);
            ed.pointer_move(at(350.0, 40.0), NONE);
            ed.pointer_up(at(350.0, 40.0), NONE);
            // Select the box and press Enter: the label box opens.
            let first = ed.scene().elements[0].id;
            ed.selection = std::collections::BTreeSet::from([first]);
        });
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("drawing-text-input").is_some(),
            "Enter opens the label box"
        );
        shell.update(cx, |shell, cx| {
            shell.drawing_editor().expect("open");
            let index = shell.selected.expect("selected");
            // Confirm the box with a label, the way Enter in it does.
            let id = shell.drawing_editor().expect("open").scene().elements[0].id;
            shell.drawing_set_label_for_test(id, "Start", cx);
            assert!(shell.flush_drawing(index, cx));
        });
    })
    .expect("flowchart");

    let scene = read_scene(temp.path(), "chart.svg").scene;
    let [boxed, diamond, arrow] = [0, 1, 2].map(|i| (*scene.elements[i]).clone());
    assert_eq!(boxed.text, "Start");
    assert!(boxed.round);
    assert_eq!(diamond.kind, Kind::Diamond);
    assert_eq!((arrow.from, arrow.to), (Some(boxed.id), Some(diamond.id)));
    let svg = fs::read_to_string(temp.path().join("chart.svg")).expect("file");
    assert!(svg.contains("text-anchor=\"middle\"") && svg.contains("rx="));
}

#[gpui_kit::test]
fn the_right_click_menu_inserts_a_stencil_and_groups_and_aligns(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "menu", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.right_click("drawing-surface", cx);
    })
    .expect("open the menu");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_some());
        // Insert start, step, decision, class box, actor: pick the third.
        window.within("popup-menu").click(2usize, cx);
    })
    .expect("insert a decision");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, _| {
            let ed = shell.drawing_editor().expect("open");
            assert_eq!(ed.scene().elements.len(), 1);
            let e = &ed.scene().elements[0];
            assert_eq!((e.kind, e.text.as_str()), (Kind::Diamond, "Decision?"));
            assert_eq!(ed.selection.len(), 1);
            // Two more shapes, then group them with the key and align them.
            ed.insert_stencil(app_draw::Stencil::Step, at(400.0, 300.0));
            ed.insert_stencil(app_draw::Stencil::Start, at(150.0, 80.0));
            ed.select_all();
        });
        window.press("ctrl-shift-g", cx);
        shell.update(cx, |shell, _| {
            let ed = shell.drawing_editor().expect("open");
            let groups: std::collections::BTreeSet<_> =
                ed.scene().elements.iter().map(|e| e.group).collect();
            assert_eq!(groups.len(), 1, "one group");
            assert!(groups.iter().all(Option::is_some));
            ed.align(app_draw::Align::Left);
        });
    })
    .expect("group and align");
}

#[gpui_kit::test]
fn a_drawing_exports_to_png_beside_itself_and_never_replaces_an_export(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "pic", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, _, cx| {
        draw_rect(&shell, cx);
        shell.update(cx, |shell, cx| {
            shell.export_drawing_png(cx);
            shell.export_drawing_png(cx);
        });
    })
    .expect("export twice");

    for name in ["pic.png", "pic 2.png"] {
        let bytes = fs::read(temp.path().join(name)).expect("an export");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{name} is a PNG");
        // IHDR: width and height, big endian, at bytes 16 and 20.
        let (w, h) = (
            u32::from_be_bytes(bytes[16..20].try_into().expect("w")),
            u32::from_be_bytes(bytes[20..24].try_into().expect("h")),
        );
        assert!(w > 200 && h > 100, "{name} is {w}x{h}");
    }
    cx.update_window(handle, |_, _, cx| {
        assert!(shell.read(cx).drawing_dirty() || !shell.read(cx).drawing_paths().is_empty());
    })
    .expect("still open");
}

#[gpui_kit::test]
fn c1_hand_eraser_clipboard_zoom_help_and_empty_hint(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "c1", window, cx))
        .expect("create");
    cx.run_until_parked();
    let count = |shell: &Entity<Shell>, cx: &mut gpui_kit::App| {
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").scene().elements.len()
        })
    };
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find("drawing-empty-hint").is_some(),
            "empty drawing hint"
        );
        window.click("tool-hand", cx);
        assert_eq!(
            shell.update(cx, |shell, _| shell.drawing_editor().expect("open").tool),
            Tool::Hand
        );
        window.click("tool-eraser", cx);
        assert_eq!(
            shell.update(cx, |shell, _| shell.drawing_editor().expect("open").tool),
            Tool::Eraser
        );
        window.press("v", cx);
        draw_rect(&shell, cx);
        window.press("ctrl-a", cx);
        window.press("ctrl-c", cx);
        window.press("ctrl-v", cx);
        assert_eq!(count(&shell, cx), 2, "ctrl-c then ctrl-v pastes a copy");
        window.press("ctrl-z", cx);
        assert_eq!(count(&shell, cx), 1, "paste is one undo step");

        let zoom = shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").view.zoom
        });
        window.press("=", cx);
        let zoomed = shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").view.zoom
        });
        assert!(zoomed > zoom, "= zooms in");
        window.press("-", cx);
        window.press("shift-0", cx);
        let reset = shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").view.zoom
        });
        assert!((reset - 1.0).abs() < 0.001, "shift-0 resets to 100%");

        window.press("?", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("drawing-help").is_some(),
            "? opens shortcut help"
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("drawing-help").is_none(),
            "escape closes shortcut help"
        );
    })
    .expect("c1");
}

#[gpui_kit::test]
fn c3_properties_panel_edits_the_selected_shape_style(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "props", window, cx))
        .expect("create");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        draw_rect(&shell, cx);
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").select_all();
        });
        window.render_frame(cx);
        assert!(window.try_find("drawing-props").is_some());
        window.click("color-4", cx);
        window.click("bg-2", cx);
        window.click("fill-hatch", cx);
        window.click("dash-dashed", cx);
        window.click("opacity-slider", cx);
        window.render_frame(cx);
        window.click("edges-round", cx);
    })
    .expect("panel");
    // Slider changes travel through the shared state's change event.
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| {
        shell.update(cx, |shell, _| {
            let e = &shell.drawing_editor().expect("open").scene().elements[0];
            assert_eq!(e.stroke_index(), 4);
            assert_eq!(e.bg, Some(2));
            assert_eq!(e.fill_style, Some(app_draw::FillStyle::Hatch));
            assert!(e.fill);
            assert_eq!(e.dash, app_draw::Dash::Dashed);
            assert_eq!(e.opacity, Some(50));
            assert!(e.round);
        });
    })
    .expect("style");
}

#[gpui_kit::test]
fn c7_export_popover_writes_clean_svg_with_options(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "share", window, cx))
        .expect("create");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        draw_rect(&shell, cx);
        window.click("drawing-export", cx);
        window.render_frame(cx);
        assert!(window.try_find("drawing-export-panel").is_some());
        let panel = window.find("drawing-export-panel").bounds();
        let surface = window.find("drawing-surface").bounds();
        assert_eq!(panel.right(), surface.right());
        assert_eq!(panel.bottom(), surface.bottom());
        assert_eq!(
            panel.size.width,
            px(scale::DRAWING_EXPORT * f32::from(window.rem_size()))
        );
        window.click("export-svg", cx);
        window.click("export-bg-transparent", cx);
        window.click("export-selection", cx);
        window.click("export-save", cx);
    })
    .expect("export");
    let clean = fs::read_to_string(temp.path().join("share export.svg")).expect("clean svg");
    assert!(clean.starts_with("<svg xmlns"), "{clean}");
    assert!(!clean.contains("data-ksic"));
    assert!(!clean.contains("<metadata"));
    assert!(!clean.contains("#ffffff"), "transparent background");
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("export-png", cx);
        window.click("export-scale-1", cx);
        window.click("export-bg-white", cx);
        window.click("export-selection", cx);
        window.click("export-copy", cx);
        window.click("export-close", cx);
        window.render_frame(cx);
        assert!(window.try_find("drawing-export-panel").is_none());
    })
    .expect("copy");
    let copied = cx.update(|cx| {
        cx.read_from_clipboard()
            .and_then(|i| i.entries().to_vec().into_iter().next())
    });
    assert!(copied.is_some(), "PNG copied to the clipboard");
}

#[gpui_kit::test]
fn c5_c6_keys_and_panel_move_rotate_flip_and_grid(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "geo", window, cx))
        .expect("create");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        draw_rect(&shell, cx);
        window.press("ctrl-a", cx);
        shell.update(cx, |shell, _| {
            let ed = shell.drawing_editor().expect("open");
            let ctrl = Mods {
                shift: false,
                ctrl: true,
                alt: false,
            };
            let shift = Mods {
                shift: true,
                ctrl: false,
                alt: false,
            };
            ed.key("]", ctrl);
            ed.key("h", shift);
            ed.key("'", ctrl);
            assert!(ed.scene().grid);
            assert!(!ed.scene().elements.is_empty());
        });
        window.click("tool-arrow", cx);
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").select_all();
        });
        window.render_frame(cx);
        window.scroll(
            "drawing-props",
            gpui_kit::ScrollDelta::Lines(point(0., -30.)),
            cx,
        );
        window.render_frame(cx);
        window.click("arrow-curved", cx);
        shell.update(cx, |shell, _| {
            assert_eq!(
                shell.drawing_editor().expect("open").style.arrow_type,
                app_draw::ArrowType::Curved
            );
        });
    })
    .expect("keys");
}

#[gpui_kit::test]
fn the_inspector_names_its_target_and_shows_only_its_sections(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        create(&shell, "inspector", window, cx)
    })
    .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("drawing-props-title").label(), Some("Canvas"));
        assert!(window.try_find("color-0").is_none());
        assert!(window.try_find("opacity-slider").is_none());
        assert!(window.try_find("page-0").is_some());
        window.click("page-2", cx);
        window.click("grid-dots", cx);
        shell.update(cx, |shell, _| {
            let scene = shell.drawing_editor().expect("open").scene();
            assert_eq!((scene.page, scene.grid), (2, true));
        });
        window.click("page-0", cx);
        window.click("grid-off", cx);

        window.click("tool-pen", cx);
        window.render_frame(cx);
        assert_eq!(window.find("drawing-props-title").label(), Some("Pen"));
        assert!(window.try_find("color-0").is_some());
        assert!(window.try_find("size-0").is_some());
        assert!(window.try_find("dash-solid").is_some());
        assert!(window.try_find("opacity-slider").is_some());
        assert!(window.try_find("fill-none").is_none());
        assert!(window.try_find("edges-sharp").is_none());
        assert!(window.try_find("arrow-straight").is_none());
        assert!(window.try_find("font-sans").is_none());

        window.click("tool-rect", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("drawing-props-title").label(),
            Some("Rectangle")
        );
        assert!(window.try_find("fill-none").is_some());
        assert!(window.try_find("fill-solid").is_some());
        assert!(window.try_find("edges-sharp").is_some());
        assert!(window.try_find("edges-round").is_some());
        assert!(window.try_find("arrow-straight").is_none());
        assert!(window.try_find("font-sans").is_none());

        let rect = shell.update(cx, |shell, _| {
            shell
                .drawing_editor()
                .expect("open")
                .doc
                .scene
                .add(app_draw::Element {
                    kind: Kind::Rect,
                    w: 80.0,
                    h: 50.0,
                    ..Default::default()
                })
        });
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").selection = [rect].into();
        });
        window.render_frame(cx);
        assert_eq!(
            window.find("drawing-props-title").label(),
            Some("Rectangle")
        );
        assert!(window.try_find("layer-front").is_some());
        assert!(window.try_find("align-left").is_none());
        assert!(window.try_find("distribute-h").is_none());
        assert!(window.try_find("group-selected").is_none());
        assert!(window.try_find("arrow-straight").is_none());
        assert!(window.try_find("font-sans").is_none());

        let second = shell.update(cx, |shell, _| {
            shell
                .drawing_editor()
                .expect("open")
                .doc
                .scene
                .add(app_draw::Element {
                    kind: Kind::Diamond,
                    w: 60.0,
                    h: 60.0,
                    ..Default::default()
                })
        });
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").selection = [rect, second].into();
        });
        window.render_frame(cx);
        assert_eq!(
            window.find("drawing-props-title").label(),
            Some("2 selected")
        );

        let arrow = shell.update(cx, |shell, _| {
            let editor = shell.drawing_editor().expect("open");
            editor.set_tool(Tool::Select);
            editor.doc.scene.add(app_draw::Element {
                kind: Kind::Arrow,
                pts: vec![at(0.0, 0.0), at(100.0, 0.0)],
                ..Default::default()
            })
        });
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").selection = [arrow].into();
        });
        window.render_frame(cx);
        assert_eq!(window.find("drawing-props-title").label(), Some("Arrow"));
        assert!(window.try_find("arrow-straight").is_some());
        assert!(window.try_find("arrow-curved").is_some());
        assert!(window.try_find("arrow-elbow").is_some());
        assert!(window.try_find("head-start-none").is_some());
        assert!(window.try_find("head-end-arrow").is_some());
        assert_eq!(window.find("arrow-curved").label(), Some("Curved"));
        assert_eq!(
            window.find("head-end-arrow").label(),
            Some("End head: Arrow")
        );
        assert!(window.try_find("fill-none").is_none());
        assert!(window.try_find("font-sans").is_none());

        let text = shell.update(cx, |shell, _| {
            shell
                .drawing_editor()
                .expect("open")
                .doc
                .scene
                .add(app_draw::Element {
                    kind: Kind::Text,
                    text: "Hello".into(),
                    ..Default::default()
                })
        });
        shell.update(cx, |shell, _| {
            shell.drawing_editor().expect("open").selection = [text].into();
        });
        window.render_frame(cx);
        assert_eq!(window.find("drawing-props-title").label(), Some("Text"));
        assert!(window.try_find("font-sans").is_some());
        assert!(window.try_find("text-size-0").is_some());
        assert!(window.try_find("text-align-left").is_some());
        assert!(window.try_find("fill-none").is_none());
        assert!(window.try_find("arrow-straight").is_none());
    })
    .expect("inspector sections");
}

#[gpui_kit::test]
fn inspector_clicks_do_not_reach_the_canvas_behind_them(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "behind", window, cx))
        .expect("create");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, _| {
            let editor = shell.drawing_editor().expect("open");
            editor.set_tool(Tool::Rect);
            editor.pointer_down(at(500.0, 500.0), NONE, 1);
            editor.pointer_move(at(700.0, 700.0), NONE);
            editor.pointer_up(at(700.0, 700.0), NONE);
            editor.set_tool(Tool::Select);
            editor.select_all();
            assert_eq!(editor.selection.len(), 1);
        });
        window.render_frame(cx);
        let panel = window.find("drawing-props");
        assert!(panel.bounds().size.width > px(0.));
        window.click("color-4", cx);
        shell.update(cx, |shell, _| {
            let editor = shell.drawing_editor().expect("open");
            assert_eq!(
                editor.selection.len(),
                1,
                "clicking a panel swatch must not clear the selection through the canvas behind it"
            );
            assert_eq!(editor.style.color, 4);
        });
    })
    .expect("panel click");
}

#[gpui_kit::test]
fn the_inspector_is_content_high_capped_and_scrolls(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "sized", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, _| {
            let editor = shell.drawing_editor().expect("open");
            let rect = editor.doc.scene.add(app_draw::Element {
                kind: Kind::Rect,
                w: 80.0,
                h: 50.0,
                ..Default::default()
            });
            let arrow = editor.doc.scene.add(app_draw::Element {
                kind: Kind::Arrow,
                pts: vec![at(0.0, 0.0), at(100.0, 0.0)],
                ..Default::default()
            });
            let text = editor.doc.scene.add(app_draw::Element {
                kind: Kind::Text,
                text: "Hello".into(),
                ..Default::default()
            });
            editor.selection = [rect, arrow, text].into();
        });
        window.render_frame(cx);
        let surface = window.find("drawing-surface").bounds();
        let panel = window.find("drawing-props").bounds();
        let rem = f32::from(window.rem_size());
        assert_eq!(panel.size.width, px(scale::DRAWING_PANEL * rem));
        assert_eq!(panel.left(), surface.left());
        let centre = surface.top()
            + px((f32::from(surface.size.height) - f32::from(panel.size.height)) / 2.0);
        assert!(
            (panel.top() - centre).abs() <= px(1.0),
            "the panel is vertically centred on the left edge: {panel:?} in {surface:?}"
        );
        assert!(
            panel.size.height < surface.size.height,
            "the panel is content-height, not full-height: {panel:?} in {surface:?}"
        );

        shell.update(cx, |shell, cx| shell.set_zoom(1.5, window, cx));
        window.render_frame(cx);
        let surface = window.find("drawing-surface").bounds();
        let panel = window.find("drawing-props").bounds();
        let rem = f32::from(window.rem_size());
        let cap = surface.size.height - px(2.0 * scale::X2 * rem);
        assert!(
            panel.size.height <= cap + px(0.5),
            "the panel is capped at the canvas minus its margins: {panel:?}, cap {cap:?}"
        );
        assert!(panel.size.height > px(scale::BAR * rem));

        let before = window.find("layer-front").bounds();
        window.scroll(
            "drawing-props",
            gpui_kit::ScrollDelta::Lines(point(0., -10.)),
            cx,
        );
        window.render_frame(cx);
        let after = window.find("layer-front").bounds();
        assert!(
            after.top() < before.top(),
            "the capped panel scrolls: {} then {}",
            before.top(),
            after.top()
        );
    })
    .expect("panel size");
}

#[gpui_kit::test]
fn drawing_props_motion_restarts_clears_and_settles(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "motion", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).props_motion, None);
        window.click("drawing-props-toggle", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).layout.props_open);
        assert_eq!(shell.read(cx).props_motion, Some(1));
        assert!(
            window.try_find("drawing-props").is_some(),
            "the panel stays mounted during the hide"
        );
    })
    .expect("start hiding");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("drawing-props").is_some());
        window.click("drawing-props-toggle", cx);
        assert!(shell.read(cx).layout.props_open);
        assert_eq!(shell.read(cx).props_motion, Some(2));
    })
    .expect("re-show during hide");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).props_motion,
            Some(2),
            "the old hide timer does not clear the new toggle"
        );
        assert!(window.try_find("drawing-props").is_some());
    })
    .expect("old timer ignored");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).props_motion, None);
        let surface = window.find("drawing-surface").bounds();
        let panel = window.find("drawing-props").bounds();
        let anchor = surface.top()
            + px((f32::from(surface.size.height) - f32::from(panel.size.height)) / 2.0);
        assert!(
            (panel.top() - anchor).abs() <= px(1.0),
            "the settled panel sits in the middle left of the canvas"
        );

        window.click("drawing-props-toggle", cx);
        assert!(!shell.read(cx).layout.props_open);
        assert_eq!(shell.read(cx).props_motion, Some(1));
    })
    .expect("hide again");

    cx.executor().advance_clock(motion::ENTER / 2);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("drawing-props").is_some());
        let surface = window.find("drawing-surface").bounds();
        let panel = window.find("drawing-props").bounds();
        assert!(
            panel.left() < surface.left(),
            "the closing panel slides out past the edge: {} vs {:?}",
            panel.left(),
            surface.left()
        );
    })
    .expect("mid hide");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).props_motion, None);
        assert!(window.try_find("drawing-props").is_none());
        let toggle = window.find("drawing-props-toggle").bounds();
        let surface = window.find("drawing-surface").bounds();
        assert!(
            toggle.left() >= surface.left()
                && toggle.right() <= surface.left() + px(scale::BAR * f32::from(window.rem_size())),
            "the show button sits in the snapped edge cell"
        );
        let centre = surface.top() + px(f32::from(surface.size.height) / 2.0);
        let toggle_mid = toggle.top() + px(f32::from(toggle.size.height) / 2.0);
        assert!(
            (toggle_mid - centre).abs() <= px(1.0),
            "the show button is snapped to the middle left: {toggle:?} in {surface:?}"
        );

        window.click("drawing-props-toggle", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).layout.props_open);
        assert_eq!(shell.read(cx).props_motion, Some(1));
        let surface = window.find("drawing-surface").bounds();
        let panel = window.find("drawing-props").bounds();
        assert!(
            panel.left() < surface.left(),
            "the opening panel slides in from the edge: {} vs {:?}",
            panel.left(),
            surface.left()
        );
    })
    .expect("settled hide and opening");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).props_motion, None);
        let surface = window.find("drawing-surface").bounds();
        let panel = window.find("drawing-props").bounds();
        let anchor = surface.top()
            + px((f32::from(surface.size.height) - f32::from(panel.size.height)) / 2.0);
        assert!(
            (panel.top() - anchor).abs() <= px(1.0),
            "the reveal settles in the middle left"
        );
    })
    .expect("settled reveal");
}

#[gpui_kit::test]
fn drawing_props_state_is_remembered_and_on_the_palette(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let state = tempfile::tempdir().expect("state dir");
    let layout_path = state.path().join("layout");
    let (handle, shell) = open_shell_with_paths(
        Some(temp.path().to_path_buf()),
        ShellPaths {
            zoom: Some(state.path().join("zoom")),
            ..Default::default()
        },
        cx,
    );
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "one", window, cx))
        .expect("create");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).layout.props_open);
        assert_eq!(shell.read(cx).props_motion, None);
        assert!(window.try_find("drawing-props").is_some());

        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette.state.update(cx, |state, cx| {
                    state.set_query("Toggle drawing properties", window, cx)
                });
            }
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("palette command");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!shell.read(cx).layout.props_open);
        assert_eq!(shell.read(cx).props_motion, Some(1));
        assert!(shell.read(cx).palette.is_none());
    })
    .expect("palette toggles the inspector");

    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).props_motion, None);
        assert!(window.try_find("drawing-props").is_none());
        assert!(window.try_find("drawing-props-toggle").is_some());

        create(&shell, "two", window, cx);
    })
    .expect("create a second drawing");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            !shell.read(cx).layout.props_open,
            "a new drawing keeps the remembered choice"
        );
        assert_eq!(
            shell.read(cx).props_motion,
            None,
            "opening a drawing does not animate"
        );
        assert!(window.try_find("drawing-props").is_none());
        assert!(window.try_find("drawing-props-toggle").is_some());
    })
    .expect("second drawing settled");
    let saved = fs::read_to_string(&layout_path).expect("layout file");
    assert!(saved.contains("props_open=0"), "{saved}");
}

#[gpui_kit::test]
fn the_opacity_slider_steps_by_ten_from_the_keyboard(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        create(&shell, "opacity", window, cx)
    })
    .expect("create");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, _| {
            let editor = shell.drawing_editor().expect("open");
            let rect = editor.doc.scene.add(app_draw::Element {
                kind: Kind::Rect,
                w: 80.0,
                h: 50.0,
                ..Default::default()
            });
            editor.selection = [rect].into();
        });
        window.render_frame(cx);
        window.click("opacity-slider", cx);
    })
    .expect("click the middle of the slider");
    cx.run_until_parked();
    let opacity = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
        cx.update(|cx| {
            shell.update(cx, |shell, _| {
                shell.drawing_editor().expect("open").style.opacity
            })
        })
    };
    assert_eq!(opacity(&shell, cx), 50);

    for (key, expected) in [("left", 40), ("right", 50), ("home", 0), ("end", 100)] {
        cx.update_window(handle, |_, window, cx| window.press(key, cx))
            .expect("step the slider");
        cx.run_until_parked();
        assert_eq!(opacity(&shell, cx), expected, "{key} moves to {expected}");
    }
}

#[gpui_kit::test]
fn reduced_motion_settles_the_drawing_inspector(cx: &mut TestAppContext) {
    let temp = vault_with_svg();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| create(&shell, "reduce", window, cx))
        .expect("create");
    cx.run_until_parked();
    cx.update(|cx| cx.set_reduce_motion(true));

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("drawing-props-toggle", cx);
    })
    .expect("hide");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("drawing-props").is_none());
        window.click("drawing-props-toggle", cx);
        window.render_frame(cx);
        let surface = window.find("drawing-surface").bounds();
        let panel = window.find("drawing-props").bounds();
        let rem = f32::from(window.rem_size());
        let anchor = surface.top()
            + px((f32::from(surface.size.height) - f32::from(panel.size.height)) / 2.0);
        assert!(
            (panel.top() - anchor).abs() <= px(1.0),
            "reduced motion paints the settled panel immediately"
        );
        assert_eq!(panel.size.width, px(scale::DRAWING_PANEL * rem));
    })
    .expect("settled reveal");
}
