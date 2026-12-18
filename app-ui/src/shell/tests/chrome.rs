use super::*;

#[gpui_kit::test]
fn info_notice_hides_after_its_time_bar_runs_out(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.trash_entry("alpha.md", window, cx));
    })
    .expect("trash the note");
    assert!(cx.update(|cx| shell.read(cx).notes_notice.is_some()));

    cx.executor()
        .advance_clock(NOTICE_DURATION + Duration::from_millis(1));
    cx.run_until_parked();
    assert!(cx.update(|cx| shell.read(cx).notes_notice.is_none()));
}

#[gpui_kit::test]
fn the_menu_bar_slides_out_from_behind_its_trigger(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.run_until_parked();

    let (closed, rem_size) = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window.try_find("menu-file").is_none(),
                "the strip starts hidden"
            );
            let trigger = window.find("menu-bar-toggle");
            assert_eq!(trigger.expanded(), Some(false));
            (trigger.bounds(), f32::from(window.rem_size()))
        })
        .expect("render the closed bar");

    let opening = cx
        .update_window(handle, |_, window, cx| {
            window.click("menu-bar-toggle", cx);
            window.render_frame(cx);
            assert_eq!(window.find("menu-bar-toggle").expanded(), Some(true));
            window.find("menu-bar-cells").bounds().origin.x
        })
        .expect("reveal the menu bar");
    cx.executor().advance_clock(motion::ENTER * 4);
    let settled = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("menu-bar-toggle").bounds(), closed);
            assert_eq!(
                window.find("menu-file").bounds().left(),
                closed.right(),
                "the strip starts at the trigger's trailing edge"
            );
            window.find("menu-bar-cells").bounds().origin.x
        })
        .expect("settle the menu bar");

    assert!(
        opening < settled,
        "the strip enters from behind the trigger: {opening:?} then {settled:?}"
    );
    let travel = f32::from(settled - opening);
    let expected = super::top_bar::MENU_STRIP_REMS * rem_size;
    assert!(
        (travel - expected).abs() < 0.5,
        "the strip sweeps its own width: {travel} px, expected {expected} px"
    );
}

#[gpui_kit::test]
fn the_file_menu_settles_down_from_above(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    let opening = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("menu-file", cx);
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("open the File menu");
    cx.executor().advance_clock(motion::ENTER * 4);
    let settled = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("settle the File menu");

    assert!(
        opening < settled,
        "the menu enters from above: {opening:?} then {settled:?}"
    );
    let drop = f32::from(settled - opening);
    assert!(
        (drop - 8.0).abs() < 0.5,
        "the menu settles 0.5rem: {opening:?} then {settled:?}"
    );
}

#[gpui_kit::test]
fn reduced_motion_opens_the_file_menu_settled(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    let opening = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("menu-file", cx);
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("open the File menu");
    cx.executor().advance_clock(motion::ENTER * 4);
    let settled = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("top-menu").bounds().origin.y
        })
        .expect("redraw the File menu");

    assert_eq!(opening, settled);
}

#[gpui_kit::test]
fn the_top_menu_cells_snap_to_the_bar(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);
    cx.run_until_parked();
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let bar = window.find("top-bar").bounds();
        let trigger = window.find("menu-bar-toggle").bounds();
        let file = window.find("menu-file").bounds();
        let view = window.find("menu-view").bounds();
        let settings = window.find("menu-settings").bounds();
        let help = window.find("menu-help").bounds();

        for (name, cell) in [
            ("File", file),
            ("View", view),
            ("Settings", settings),
            ("Help", help),
        ] {
            assert_eq!(cell.top(), bar.top(), "{name} starts at the bar's top edge");
            assert_eq!(
                cell.size.height,
                bar.size.height - px(1.),
                "{name} fills the bar down to its bottom hairline"
            );
        }
        assert_eq!(
            trigger.left(),
            bar.left(),
            "the trigger sits flush with the rail below"
        );
        assert_eq!(file.left(), trigger.right(), "File follows the trigger");
        assert_eq!(file.right(), view.left(), "File and View abut");
        assert_eq!(view.right(), settings.left(), "View and Settings abut");
        assert_eq!(settings.right(), help.left(), "Settings and Help abut");

        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("top-menu").bounds().left(),
            view.left(),
            "the panel hangs from its cell"
        );
    })
    .expect("render the top bar");
}

#[gpui_kit::test]
fn linux_windows_request_an_app_drawn_window_bar(cx: &mut TestAppContext) {
    cx.update(|cx| {
        #[cfg(target_os = "linux")]
        {
            assert!(matches!(
                crate::workspace_options(None, cx).window_decorations,
                Some(gpui_kit::WindowDecorations::Client)
            ));
            assert!(matches!(
                crate::onboarding_options(cx).window_decorations,
                Some(gpui_kit::WindowDecorations::Client)
            ));
        }
    });
}

#[gpui_kit::test]
fn server_decorations_leave_the_native_window_controls_alone(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("window-controls").is_none());
    })
    .expect("render server-decorated top bar");
}

#[gpui_kit::test]
fn client_decorated_top_bar_owns_the_window_controls(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let jump_before = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.find("top-bar-jump").bounds().center().x
        })
        .expect("measure the jump control");
    cx.simulate_window_decorations_change(
        handle,
        gpui_kit::Decorations::Client {
            tiling: gpui_kit::Tiling::default(),
        },
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let bar = window.find("top-bar").bounds();
        let controls = window.find("window-controls").bounds();
        let minimize = window.find("window-minimize").bounds();
        let maximize = window.find("window-maximize").bounds();
        let close = window.find("window-close").bounds();
        let cell = px(scale::BAR * f32::from(window.rem_size()));
        for (name, cell_bounds) in [
            ("minimize", minimize),
            ("maximize", maximize),
            ("close", close),
        ] {
            assert_eq!(cell_bounds.size.width, cell, "{name} cell width");
            assert_eq!(cell_bounds.top(), bar.top(), "{name} fills the bar top");
            assert_eq!(
                cell_bounds.size.height,
                bar.size.height - px(1.),
                "{name} fills the bar down to the hairline"
            );
        }
        assert_eq!(
            minimize.left(),
            controls.left() + px(1.),
            "minimize leads the group after its hairline"
        );
        assert_eq!(maximize.left(), minimize.right());
        assert_eq!(close.left(), maximize.right());
        assert_eq!(close.right(), bar.right(), "close is flush with the edge");
        assert_eq!(
            window.find("top-bar-jump").bounds().center().x,
            jump_before,
            "the trailing controls keep the jump control centred"
        );
    })
    .expect("render client-decorated top bar");
}

#[gpui_kit::test]
fn window_close_with_unsaved_changes_opens_the_quit_prompt(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);
    cx.simulate_window_decorations_change(
        handle,
        gpui_kit::Decorations::Client {
            tiling: gpui_kit::Tiling::default(),
        },
    );

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("window-close", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).quit_prompt_open);
        assert!(window.try_find("quit-prompt").is_some());
    })
    .expect("close a dirty workspace");
}

#[gpui_kit::test]
fn theme_is_dark_with_the_single_accent(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::init(cx, &app_runtime::Theme::Dark, &[]);

        let theme = Theme::global(cx);
        assert_eq!(theme.mode, ThemeMode::Dark);
        assert_eq!(theme.colors.ring, crate::theme::builtin_accent(true));
        assert_eq!(theme.colors.caret, crate::theme::builtin_accent(true));
        assert_eq!(theme.radius, px(0.));
        assert_eq!(theme.radius_lg, px(0.));
    });
}

#[gpui_kit::test]
fn light_theme_keeps_the_single_accent(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::init(cx, &app_runtime::Theme::Light, &[]);

        let theme = Theme::global(cx);
        assert_eq!(theme.mode, ThemeMode::Light);
        assert_eq!(theme.colors.ring, crate::theme::builtin_accent(false));
        assert_eq!(theme.colors.caret, crate::theme::builtin_accent(false));
        assert_eq!(theme.radius, px(0.));
        assert_eq!(theme.radius_lg, px(0.));
    });
}

#[gpui_kit::test]
fn shell_renders_its_regions_and_empty_state(cx: &mut TestAppContext) {
    let (handle, _) = open_shell(None, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);

        // Nothing to browse: the no-vault state owns the window; the rail and
        // sidebar wait for a vault.
        assert!(window.try_find("sidebar").is_none());
        assert!(window.try_find("sidebar-rail").is_none());
        assert!(window.try_find("sidebar-empty").is_none());
        assert_eq!(window.find("content").label(), Some("No vault open"));
        assert_eq!(window.find("status-vault").label(), Some("No vault open"));
        // First-run setup owns its own window; a shell without a vault still
        // keeps the File menu's way in.
        assert!(window.try_find("onboarding-name").is_none());
        assert!(window.try_find("content-choose-vault").is_some());
    })
    .expect("render shell");
}

#[test]
fn zoom_is_clamped_and_read_from_disk() {
    assert_eq!(clamp_zoom(0.1), 0.5);
    assert_eq!(clamp_zoom(3.0), 2.0);
    assert_eq!(clamp_zoom(f32::NAN), 1.0);
    assert_eq!(clamp_zoom(1.06), 1.1);

    let temp = tempfile::tempdir().expect("temp dir");
    let path = temp.path().join("zoom");
    fs::write(&path, "1.20\n").expect("zoom file");
    assert_eq!(load_zoom(&path), 1.2);
    fs::write(&path, "nope").expect("bad zoom file");
    assert_eq!(load_zoom(&path), 1.0);
    assert_eq!(load_zoom(&temp.path().join("missing")), 1.0);
}

#[test]
fn sidebar_width_is_clamped_and_read_from_disk() {
    assert_eq!(clamp_sidebar_width(1.0), SIDEBAR_MIN_WIDTH);
    assert_eq!(clamp_sidebar_width(100.0), SIDEBAR_MAX_WIDTH);
    assert_eq!(clamp_sidebar_width(f32::NAN), SIDEBAR_WIDTH);

    let temp = tempfile::tempdir().expect("temp dir");
    let path = temp.path().join("sidebar-width");
    fs::write(&path, "20.50\n").expect("width file");
    assert_eq!(load_sidebar_width(&path), 20.5);
    fs::write(&path, "nope").expect("bad width file");
    assert_eq!(load_sidebar_width(&path), SIDEBAR_WIDTH);
    assert_eq!(
        load_sidebar_width(&temp.path().join("missing")),
        SIDEBAR_WIDTH
    );
}

#[gpui_kit::test]
fn the_sidebar_splitter_resizes_by_arrow_key_and_clamps(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let width = |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.sidebar_width);

    let _ = cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let split = shell.read(cx).sidebar_split.clone();
        window.focus(&split, cx);
        window.press("right", cx);
    });
    assert_eq!(width(cx), SIDEBAR_WIDTH + 1.0);
    let _ = cx.update_window(handle, |_, window, cx| {
        window.press("left", cx);
        window.press("left", cx);
    });
    assert_eq!(width(cx), SIDEBAR_WIDTH - 1.0);
    let _ = cx.update_window(handle, |_, window, cx| {
        for _ in 0..40 {
            window.press("left", cx);
        }
    });
    assert_eq!(width(cx), SIDEBAR_MIN_WIDTH);
}

#[gpui_kit::test]
fn dragging_the_sidebar_edge_resizes_and_clamps(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    // A 32px rail then the default 248px sidebar: the grab band is at 276..280.
    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(278.),
                y: px(120.),
            },
            Point {
                x: px(394.),
                y: px(120.),
            },
            cx,
        );
    });
    assert_eq!(shell.read_with(cx, |shell, _| shell.sidebar_width), 22.625);

    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(392.),
                y: px(120.),
            },
            Point {
                x: px(40.),
                y: px(120.),
            },
            cx,
        );
        // The rail keeps its 32px; only the pane body clamps with the drag.
        let sidebar = window.find("sidebar").bounds();
        let rail = window.find("sidebar-rail").bounds();
        let last = window.find("tab-garden").bounds();
        assert_eq!(sidebar.size.width, px(160.));
        assert_eq!(rail.size.width, px(32.));
        assert!(last.right() <= rail.right());
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.sidebar_width),
        SIDEBAR_MIN_WIDTH
    );

    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(190.),
                y: px(120.),
            },
            Point {
                x: px(700.),
                y: px(120.),
            },
            cx,
        );
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.sidebar_width),
        SIDEBAR_MAX_WIDTH
    );
}

#[gpui_kit::test]
fn the_notes_cell_follows_the_front_tab_not_the_sidebar(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-calendar", cx);
        window.render_frame(cx);
        assert!(shell.read(cx).layout.sidebar, "sidebar stays open");
        assert_eq!(window.find("tab-notes").selected(), Some(false));
        assert_eq!(window.find("tab-calendar").selected(), Some(true));
    })
    .expect("render calendar tab");
}

#[gpui_kit::test]
fn the_rail_is_four_views_then_the_sidebar_toggle_and_create_actions(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rail = window.find("sidebar-rail").bounds();
        assert_eq!(rail.size.width, px(32.));
        let ids = [
            "tab-home",
            "tab-notes",
            "tab-calendar",
            "tab-garden",
            "rail-sidebar",
            "rail-new-note",
            "rail-new-folder",
            "rail-new-drawing",
        ];
        let mut bottom = rail.top();
        for id in ids {
            let cell = window.find(id).bounds();
            assert!(cell.top() >= bottom, "{id} overlaps the cell above");
            assert!(cell.right() <= rail.right());
            assert_eq!(cell.size.height, px(32.), "{id} is one bar high");
            bottom = cell.bottom();
        }
        // The last cell sits on the rail's bottom edge, the group below the views.
        assert!(rail.bottom() - bottom <= px(1.));
        assert!(
            window.find("tab-garden").bounds().bottom()
                <= window.find("rail-sidebar").bounds().top()
        );
        // The smallest window still holds both groups without overlap.
        window.resize(size(px(640.), px(480.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        let views_end = window.find("tab-garden").bounds().bottom();
        let actions_start = window.find("rail-sidebar").bounds().top();
        assert!(
            views_end <= actions_start,
            "views end at {views_end:?}, actions start at {actions_start:?}"
        );
        // Links live in the right panel.
        assert!(window.try_find("tab-links").is_none());

        window.click("rail-new-note", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewNote)
        );
        window.press("escape", cx);
        window.render_frame(cx);

        window.click("rail-new-folder", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewFolder)
        );
        window.press("escape", cx);
        window.render_frame(cx);

        window.click("rail-new-drawing", cx);
        window.render_frame(cx);
        assert_eq!(
            shell.read(cx).palette.as_ref().map(|palette| palette.mode),
            Some(PaletteMode::NewDrawing)
        );
    })
    .expect("rail cells");
}

#[gpui_kit::test]
fn dragging_the_right_sided_sidebar_edge_resizes(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update(|cx| shell.update(cx, |shell, cx| shell.toggle_sidebar_side(cx)));

    // An 800px window puts the 32px rail at 768..800, the right sidebar at
    // 518..768 and its grab band at 518..523.
    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(520.),
                y: px(120.),
            },
            Point {
                x: px(400.),
                y: px(120.),
            },
            cx,
        );
    });
    assert_eq!(shell.read_with(cx, |shell, _| shell.sidebar_width), 25.0);

    let _ = cx.update_window(handle, |_, window, cx| {
        window.drag(
            Point {
                x: px(368.),
                y: px(120.),
            },
            Point {
                x: px(780.),
                y: px(120.),
            },
            cx,
        );
        assert_eq!(window.find("sidebar").bounds().size.width, px(160.));
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.sidebar_width),
        SIDEBAR_MIN_WIDTH
    );
}

#[test]
fn file_urls_encode_spaces_and_windows_drive_letters() {
    assert_eq!(
        file_url(Path::new("/home/a b/settings.json")),
        "file:///home/a%20b/settings.json"
    );
    assert_eq!(
        file_url(Path::new(r"C:\Users\A B\x.json")),
        "file:///C:/Users/A%20B/x.json"
    );
}

#[gpui_kit::test]
fn zoom_keys_scale_the_rem_and_clamp(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

    fn press(handle: AnyWindowHandle, key: &str, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| window.press(key, cx))
            .expect("zoom key");
        cx.run_until_parked();
    }
    fn rem(handle: AnyWindowHandle, cx: &mut TestAppContext) -> f32 {
        cx.update_window(handle, |_, window, _| f32::from(window.rem_size()))
            .expect("rem size")
    }

    assert_eq!(rem(handle, cx), 16.0);

    press(handle, "ctrl-=", cx);
    assert!((rem(handle, cx) - 17.6).abs() < 0.01);
    let label = cx
        .update_window(handle, |_, window, _| {
            window.find("status-zoom").label().map(str::to_owned)
        })
        .expect("zoom label");
    assert!(
        label.as_ref().is_some_and(|label| label.contains("110%")),
        "{label:?}"
    );

    press(handle, "ctrl--", cx);
    assert_eq!(rem(handle, cx), 16.0);

    for _ in 0..20 {
        press(handle, "ctrl--", cx);
    }
    assert!((rem(handle, cx) - 8.0).abs() < 0.01);
    assert_eq!(cx.update(|cx| shell.read(cx).zoom), 0.5);

    for _ in 0..30 {
        press(handle, "ctrl-=", cx);
    }
    assert!((rem(handle, cx) - 32.0).abs() < 0.01);
    assert_eq!(cx.update(|cx| shell.read(cx).zoom), 2.0);

    press(handle, "ctrl-0", cx);
    assert!((rem(handle, cx) - 16.0).abs() < 0.01);
}

#[gpui_kit::test]
fn editor_font_size_keys_menu_and_persists_in_ksic(cx: &mut TestAppContext) {
    let vault = note_fixture();
    let config = tempfile::tempdir().expect("config dir");
    write(
        &vault.path().join(".ksic/settings.json"),
        r#"{"inbox":"Capture.md"}"#,
    );
    let app = AppPaths::from_dirs(
        config.path().to_path_buf(),
        config.path().join("data"),
        config.path().join("state"),
    );
    let (handle, shell) = open_shell_with_paths(
        Some(vault.path().to_path_buf()),
        ShellPaths {
            app: Some(app.clone()),
            ..Default::default()
        },
        cx,
    );
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("first frame");
    let row_height = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
        cx.update(|cx| {
            active_editor(shell.read(cx))
                .read(cx)
                .row_layout()
                .first()
                .map(|(_, height)| f32::from(*height))
                .expect("editor painted")
        })
    };
    let before = row_height(&shell, cx);
    assert_eq!(cx.update(|cx| shell.read(cx).editor_font_size), 14);

    reveal_menu_bar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        window.click("menu-view-editor-font-in", cx);
        window.render_frame(cx);
    })
    .expect("menu increase");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).editor_font_size), 15);
    let after = row_height(&shell, cx);
    assert!(after > before, "editor text grew: {before} -> {after}");
    cx.update(|cx| assert_eq!(Theme::global(cx).mono_font_size, px(15.0)));

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-shift-=", cx);
        window.render_frame(cx);
    })
    .expect("key increase");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).editor_font_size), 16);

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-shift--", cx);
        window.render_frame(cx);
    })
    .expect("key decrease");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).editor_font_size), 15);

    let saved =
        fs::read_to_string(vault.path().join(".ksic/settings.json")).expect("vault settings");
    assert!(saved.contains(r#""editor_font_size": 15"#), "{saved}");
    assert!(saved.contains(r#""inbox": "Capture.md""#), "{saved}");
    let loaded = app_runtime::Config::load_for(&app, Some(vault.path()));
    assert_eq!(loaded.settings.editor_font_size, 15);
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);

    cx.update_window(handle, |_, window, cx| {
        window.press("ctrl-shift-0", cx);
        window.render_frame(cx);
    })
    .expect("key reset");
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| shell.read(cx).editor_font_size), 14);
}

#[gpui_kit::test]
fn top_bar_view_menu_exposes_panes(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        // Reset is an action: disabled at 100%, never a checked option.
        assert_eq!(window.find("menu-view-zoom-reset").selected(), Some(false));
        assert_eq!(
            menu_rows(window),
            [
                "Notes",
                "Home",
                "Calendar",
                "Reading view",
                "Readable line width",
                "Smooth scrolling",
                "Garden wind",
                "Show file extensions",
                "Backlinks, outline and events",
                "Sidebar",
                "Status bar",
                "Sidebar on the right",
                "Theme…",
                "Dark theme",
                "Full screen",
                "Zoom in",
                "Zoom out",
                "Reset zoom",
                "Increase editor font size",
                "Decrease editor font size",
                "Reset editor font size"
            ]
        );
        window.click("menu-view-zoom-in", cx);
        window.render_frame(cx);
        let label = window
            .find("status-zoom")
            .label()
            .expect("zoom label")
            .to_owned();
        assert!(label.contains("110%"), "{label:?}");
        assert!(menu_rows(window).is_empty());
    })
    .expect("view menu");
}

#[gpui_kit::test]
fn view_menu_hides_panels_and_moves_the_sidebar(cx: &mut TestAppContext) {
    // A vault keeps the sidebar real: without one the no-vault state owns the
    // window whatever the stored layout says.
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    let view_row = |row: &'static str, cx: &mut TestAppContext| {
        reveal_menu_bar(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("menu-view", cx);
            window.render_frame(cx);
            window.click(row, cx);
            window.render_frame(cx);
        })
        .expect("run a View row");
    };

    view_row("menu-view-sidebar", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!shell.read(cx).layout.sidebar);
        // The panel stays mounted for its collapse; the rail keeps the way back.
        assert!(window.try_find("sidebar-rail").is_some());
    })
    .expect("hide the sidebar");
    view_row("menu-view-status", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("status").is_none());
        assert!(!shell.read(cx).layout.status_bar);
    })
    .expect("hide panels");

    cx.executor().advance_clock(motion::ENTER * 4);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("sidebar").is_none());
    })
    .expect("sidebar gone");

    view_row("menu-view-sidebar", cx);
    view_row("menu-view-sidebar-right", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(shell.read(cx).layout.sidebar_side, SidebarSide::Right);
        assert!(window.try_find("sidebar").is_some());
    })
    .expect("restore and move the sidebar");
}

#[gpui_kit::test]
fn view_menu_readable_width_centers_notes_and_persists(cx: &mut TestAppContext) {
    let temp = fixture_vault();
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
    reveal_menu_bar(handle, cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.resize(size(px(1400.), px(900.)));
        window.bounds_changed(cx);
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            shell.open_note("alpha.md".into(), OpenMode::Replace, window, cx)
        });
    })
    .expect("open alpha");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).layout.readable_width);
        let pane = window.find("note-editor").bounds();
        let column = window.find("note-editor-column").bounds();
        assert_eq!(
            column.size.width,
            px(32. * f32::from(window.rem_size())),
            "{column:?}"
        );
        assert!(
            column.left() > pane.left() && column.right() < pane.right(),
            "centered: {column:?} in {pane:?}"
        );

        window.click("menu-view", cx);
        window.render_frame(cx);
        window.click("menu-view-readable-width", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).layout.readable_width);
        let pane = window.find("note-editor").bounds();
        let column = window.find("note-editor-column").bounds();
        assert_eq!(column.size.width, pane.size.width, "{column:?} in {pane:?}");

        // Reading shares the same measure.
        window.press("f5", cx);
        window.render_frame(cx);
        let pane = window.find("note-preview").bounds();
        let column = window.find("note-preview-column").bounds();
        assert_eq!(column.size.width, pane.size.width, "{column:?} in {pane:?}");
    })
    .expect("readable width");

    let saved = fs::read_to_string(&layout_path).expect("saved layout");
    assert!(saved.contains("readable_width=0"), "{saved}");
    assert!(!Layout::load(&layout_path).readable_width);
}

#[gpui_kit::test]
fn view_menu_switches_the_garden_wind_and_persists(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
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
    assert!(
        cx.update(|cx| shell.read(cx).layout.garden_wind),
        "it blows by default"
    );

    reveal_menu_bar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(window.find("menu-view-garden-wind").selected(), Some(true));
        window.click("menu-view-garden-wind", cx);
        window.render_frame(cx);
    })
    .expect("switch the wind off");
    cx.run_until_parked();

    assert!(!cx.update(|cx| shell.read(cx).layout.garden_wind));
    let saved = fs::read_to_string(&layout_path).expect("saved layout");
    assert!(saved.contains("garden_wind=0"), "{saved}");
    assert!(!Layout::load(&layout_path).garden_wind);
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .command_list()
                .iter()
                .any(|(label, _)| *label == "Toggle garden wind")
        );
    });
}

#[gpui_kit::test]
fn view_menu_shows_file_extensions_and_persists(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    write(&temp.path().join("folder/beta.md"), "# Beta\n");
    write(
        &temp.path().join("sketch.svg"),
        &app_draw::to_svg(&app_draw::Scene::new()),
    );
    write(&temp.path().join("report.pdf"), "pdf");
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

    assert!(!cx.update(|cx| shell.read(cx).layout.show_extensions));
    assert!(
        cx.update(|cx| shell.read(cx).title_text())
            .starts_with("alpha - ")
    );
    cx.update(|cx| {
        assert!(
            shell
                .read(cx)
                .command_list()
                .iter()
                .any(|(label, _)| *label == "Toggle file extensions")
        );
    });

    reveal_menu_bar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-view", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("menu-view-file-extensions").selected(),
            Some(false)
        );
        window.click("menu-view-file-extensions", cx);
        window.render_frame(cx);
    })
    .expect("enable file extensions");
    cx.run_until_parked();

    assert!(cx.update(|cx| shell.read(cx).layout.show_extensions));
    assert!(
        cx.update(|cx| shell.read(cx).title_text())
            .starts_with("alpha.md - ")
    );
    let saved = fs::read_to_string(&layout_path).expect("saved layout");
    assert!(saved.contains("show_extensions=1"), "{saved}");
    assert!(Layout::load(&layout_path).show_extensions);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("toggle file", window, cx));
            }
        });
        window.render_frame(cx);
        assert!(command_rows(window).contains(&"Toggle file extensions".to_owned()));
        window.press("enter", cx);
    })
    .expect("toggle file extensions from the palette");
    cx.run_until_parked();

    assert!(!cx.update(|cx| shell.read(cx).layout.show_extensions));
    assert!(
        cx.update(|cx| shell.read(cx).title_text())
            .starts_with("alpha - ")
    );
    let saved = fs::read_to_string(&layout_path).expect("saved layout");
    assert!(saved.contains("show_extensions=0"), "{saved}");
}

#[gpui_kit::test]
fn top_bar_settings_menu_lists_config_files(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    reveal_menu_bar(handle, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-settings", cx);
        window.render_frame(cx);
        assert_eq!(
            menu_rows(window),
            [
                "Change vault folder…",
                "Open config folder",
                "Open settings.json",
                "Open keymap.json",
                "About ksic"
            ]
        );
    })
    .expect("settings menu");
}

#[gpui_kit::test]
fn status_bar_reports_the_caret_line_and_column(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    append_to_editor(handle, "!", cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("status-caret").label(),
            Some("Line 4, column 7")
        );
    })
    .expect("caret status");
}

#[gpui_kit::test]
fn the_top_menu_works_by_keyboard(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(None, cx);
    cx.run_until_parked();
    let open = |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.open_menu);
    let _ = cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("f10", cx);
        window.render_frame(cx);
    });
    assert_eq!(open(cx), Some(TopMenu::File));

    // Right switches menu; Left wraps back; Down then Up wrap the row highlight.
    let _ = cx.update_window(handle, |_, window, cx| {
        window.press("right", cx);
        window.render_frame(cx);
    });
    assert_eq!(open(cx), Some(TopMenu::View));
    let _ = cx.update_window(handle, |_, window, cx| {
        window.press("left", cx);
        window.render_frame(cx);
        window.press("up", cx);
        window.render_frame(cx);
    });
    let (cursor, rows) = shell.read_with(cx, |s, _| (s.menu_cursor, s.menu_actions.borrow().len()));
    assert_eq!(cursor, Some(rows - 1));

    // Enter runs the highlighted row and closes the menu; Escape also closes.
    let _ = cx.update_window(handle, |_, window, cx| {
        window.press("enter", cx);
    });
    assert_eq!(open(cx), None);
    let _ = cx.update_window(handle, |_, window, cx| {
        window.press("f10", cx);
        window.press("escape", cx);
    });
    assert_eq!(open(cx), None);
}

#[gpui_kit::test]
fn a_stale_background_result_is_dropped(cx: &mut TestAppContext) {
    let (handle, shell) = open_shell(None, cx);
    cx.run_until_parked();
    let landed = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let _ = cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            for (value, fresh) in [(1, true), (2, false)] {
                let landed = landed.clone();
                shell.spawn_guarded(
                    window,
                    cx,
                    move || value,
                    move |_| fresh,
                    move |_, value, _, _| landed.borrow_mut().push(value),
                );
            }
        });
    });
    cx.run_until_parked();
    assert_eq!(*landed.borrow(), vec![1]);
}

#[gpui_kit::test]
fn a_click_outside_the_top_bar_folds_the_menu_strip(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    reveal_menu_bar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("note-editor", cx);
        window.render_frame(cx);
        assert!(!shell.read(cx).menu_bar_open, "a bare strip folds");
    })
    .expect("fold a bare strip");

    reveal_menu_bar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-file", cx);
        window.render_frame(cx);
        window.click("note-editor", cx);
        window.render_frame(cx);
        let shell = shell.read(cx);
        assert!(
            shell.open_menu.is_none() && !shell.menu_bar_open,
            "menu and strip fold together"
        );
    })
    .expect("fold an open menu");
}

#[test]
fn the_starter_settings_and_keymap_files_load_without_warnings() {
    let config = tempfile::tempdir().expect("config dir");
    let vault = tempfile::tempdir().expect("vault");
    let paths = app_runtime::AppPaths::from_dirs(
        config.path().to_path_buf(),
        "/data".into(),
        "/state".into(),
    );
    for (name, starter) in [
        ("settings.json", top_bar::SETTINGS_STARTER.to_owned()),
        ("keymap.json", top_bar::keymap_starter()),
    ] {
        paths
            .ensure_vault_file(Some(vault.path()), name, &starter)
            .expect("starter");
    }
    let loaded = app_runtime::Config::load_for(&paths, Some(vault.path()));
    assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    assert!(loaded.keymap.bindings.is_empty());
}

#[gpui_kit::test]
fn the_window_title_names_the_note_the_vault_and_unsaved_text(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let vault = temp
        .path()
        .file_name()
        .expect("vault name")
        .to_string_lossy()
        .into_owned();

    assert_eq!(
        cx.update(|cx| shell.read(cx).title_text()),
        format!("alpha - {vault} - ksic")
    );
    append_to_editor(handle, "!", cx);
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("frame");
    assert_eq!(
        cx.update(|cx| shell.read(cx).title_text()),
        format!("* alpha - {vault} - ksic")
    );
}

#[gpui_kit::test]
fn palette_commands_show_their_key(cx: &mut TestAppContext) {
    let temp = palette_fixture();
    let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        window.render_frame(cx);
        let key = window
            .find("command-key-Go to note")
            .label()
            .map(str::to_owned);
        assert!(
            key.as_deref().is_some_and(|key| key.ends_with('P')),
            "{key:?}"
        );
        // A command without a key keeps the plain row.
        assert!(window.try_find("command-key-New folder").is_none());
        assert!(command_rows(window).contains(&"Go to note".to_owned()));
    })
    .expect("command palette");
}

#[gpui_kit::test]
fn settings_and_keymap_mistakes_show_a_warning_toast(cx: &mut TestAppContext) {
    let temp = note_fixture();
    write(&temp.path().join(".ksic/settings.json"), r#"{"theme": 7}"#);
    write(
        &temp.path().join(".ksic/keymap.json"),
        r#"{"palette::OpenNotez": "ctrl-k"}"#,
    );
    let config = tempfile::tempdir().expect("config dir");
    let (_, shell) = open_shell_with_app_paths(temp.path(), config.path(), cx);
    cx.run_until_parked();

    let notice = cx
        .update(|cx| shell.read(cx).notes_notice.clone())
        .expect("a warning toast");
    assert_eq!(notice.tone, NoticeTone::Danger);
    assert!(notice.message.contains("theme"), "{}", notice.message);
    assert!(notice.message.contains("(+1 more)"), "{}", notice.message);
}

#[gpui_kit::test]
fn a_resized_window_saves_its_size(cx: &mut TestAppContext) {
    let temp = note_fixture();
    let state = tempfile::tempdir().expect("state dir");
    let (handle, _) = open_shell_with_paths(
        Some(temp.path().to_path_buf()),
        ShellPaths {
            zoom: Some(state.path().join("zoom")),
            ..Default::default()
        },
        cx,
    );
    cx.update_window(handle, |_, window, cx| {
        window.resize(size(px(1000.), px(700.)));
        window.bounds_changed(cx);
    })
    .expect("resize");

    let saved = fs::read_to_string(state.path().join("window")).expect("saved window");
    assert!(saved.contains(" 1000 700"), "{saved}");
}

#[gpui_kit::test]
fn wheel_steps_glide_unless_smooth_scrolling_is_off(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("long.md"), &"line\n\n".repeat(400));
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let wheel = gpui_kit::ScrollDelta::Lines(point(0., -3.));
    let offset =
        |cx: &mut TestAppContext| cx.update(|cx| shell.read(cx).note_at(0).scroll.offset().y);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.scroll("note-editor", wheel, cx);
    })
    .expect("one wheel step");
    // The jump is taken back and replayed over the entrance figure.
    assert!(offset(cx) > px(-1.), "the step jumped: {:?}", offset(cx));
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
    assert!(settled < px(-20.), "the glide did not arrive: {settled:?}");

    cx.update(|cx| shell.update(cx, |shell, cx| shell.toggle_smooth_scroll(cx)));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.scroll("note-editor", wheel, cx);
    })
    .expect("a step with smooth scrolling off");
    assert!(
        offset(cx) < settled - px(20.),
        "the step did not jump: {:?} from {settled:?}",
        offset(cx)
    );
}
