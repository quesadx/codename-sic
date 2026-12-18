use super::*;

#[gpui_kit::test]
fn the_garden_opens_from_its_rail_cell_and_from_the_palette(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(!shell.read(cx).garden_selected());
        window.click("tab-garden", cx);
        assert!(shell.read(cx).garden_selected(), "the rail cell opens it");
        window.press("escape", cx);
        assert!(
            shell.read(cx).garden_selected(),
            "Escape does not close the garden"
        );
        shell.update(cx, |shell, cx| shell.show_home(window, cx));
        assert!(!shell.read(cx).garden_selected());
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("garden", window, cx));
            }
        });
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Go to garden", "Toggle garden wind"]);
        window.press("enter", cx);
    })
    .expect("garden from the palette");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.read(cx).garden_selected());
        assert!(shell.read(cx).view_active());
        assert!(window.try_find("tab-close:view:garden").is_some());
        assert!(window.try_find("garden-loading").is_some() || window.try_find("garden").is_some());
    })
    .expect("garden open");
}

#[gpui_kit::test]
fn an_empty_garden_ignores_the_arrows_and_escape(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("empty vault");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("garden-empty").is_some());
        window.press("down", cx);
        assert!(
            shell.read(cx).garden_selected(),
            "an empty garden has nowhere to move, so an arrow must not close it"
        );
        window.press("escape", cx);
        assert!(
            shell.read(cx).garden_selected(),
            "Escape never closes the garden"
        );
    })
    .expect("empty garden keys");
}

#[test]
fn the_garden_has_no_plumbing_plants() {
    let temp = plumbing_fixture();
    let vault = Vault::open(temp.path()).expect("vault");
    let index = panes::pane_index(&vault, None).expect("index");
    let notes = index.note_summaries().expect("summaries");
    let edges = index.link_edges().expect("edges");
    let garden = garden::Garden::build(notes, edges);

    let mut paths: Vec<&str> = garden
        .plants
        .iter()
        .map(|plant| plant.path.as_str())
        .collect();
    paths.sort_unstable();
    assert_eq!(paths, ["alpha.md", "folder/beta.md", "zeta.md"]);
}

#[gpui_kit::test]
fn the_garden_legend_starts_folded_and_opens_from_its_button(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();

    let hidden = |shell: &Entity<Shell>, cx: &mut App| {
        shell
            .read(cx)
            .garden_view()
            .is_some_and(|view| view.legend_hidden)
    };
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(hidden(&shell, cx), "the legend starts folded to its bar");
        assert!(window.try_find("garden-arrange").is_some());
        assert!(window.try_find("garden-legend-toggle").is_some());
        assert!(
            window.try_find(garden::Specimen::Plant.id()).is_none(),
            "folded, the card is the bar alone"
        );
        window.click("garden-legend-toggle", cx);
        window.render_frame(cx);
        assert!(!hidden(&shell, cx), "the button opens it");
        // Open, the same button folds it again; a press on the card is not a click
        // on a plant.
        window.click("garden-legend-toggle", cx);
        window.render_frame(cx);
        assert!(hidden(&shell, cx));
        assert!(shell.read(cx).garden_selected());
    })
    .expect("garden legend");
}

#[gpui_kit::test]
fn the_open_legend_pictures_every_mark_and_docks_in_the_corner(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("garden-legend-toggle", cx);
        window.render_frame(cx);
        let rem = f32::from(window.rem_size());
        for specimen in garden::Specimen::ALL {
            let row = window.find(specimen.id());
            assert_eq!(
                row.label(),
                Some(format!("{} - {}", specimen.name(), specimen.meaning()).as_str())
            );
            // Each row is a picture beside two lines, 2.5rem high, on the 4px rhythm.
            assert_eq!(f32::from(row.bounds().size.height), rem * scale::X10);
        }
        assert!(
            window.try_find_by_label("Moving").is_none()
                && window.try_find("garden-keys").is_none(),
            "the key shows marks, not shortcuts"
        );
        // Flush against the pane's top and right edges, hairlines on its open sides.
        let (pane, card) = (
            window.find("garden").bounds(),
            window.find("garden-legend").bounds(),
        );
        assert_eq!(card.top(), pane.top());
        assert_eq!(card.right(), pane.right());
        assert!(
            card.bottom() <= pane.bottom(),
            "a short window scrolls the rows"
        );
    })
    .expect("open legend");
}

#[gpui_kit::test]
fn plus_minus_and_zero_zoom_the_garden_within_limits(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let zoom = |cx: &gpui_kit::App| shell.read(cx).garden_view().map_or(0., |view| view.zoom);
        assert_eq!(zoom(cx), 1.);
        window.press("=", cx);
        assert!(zoom(cx) > 1., "= zooms in");
        window.press("-", cx);
        window.press("-", cx);
        assert!(zoom(cx) < 1., "- zooms out");
        for _ in 0..20 {
            window.press("-", cx);
        }
        assert_eq!(zoom(cx), 0.5, "zoom stops at its floor");
        window.press("0", cx);
        assert_eq!(zoom(cx), 1., "0 resets");
        // The window zoom is a different thing and stays put.
        assert_eq!(shell.read(cx).zoom, 1.);
    })
    .expect("garden zoom");
}

#[gpui_kit::test]
fn arranging_carries_a_bed_cell_by_cell_and_saves_where_it_lands(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();

    let rem = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            f32::from(window.rem_size())
        })
        .expect("first frame");
    let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
    let view_of = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
        cx.update_window(handle, |_, _, cx| {
            let shell = shell.read(cx);
            let view = shell.garden_view().expect("garden tab");
            (
                view.cells(),
                view.refused(),
                view.crowded(),
                view.bed_point(0, rem),
                view.bed_point(1, rem),
            )
        })
        .expect("garden view")
    };
    let (start, _, crowded, first, second) = view_of(&shell, cx);
    assert_eq!(start.len(), 2, "the root and `folder`");
    assert!(!crowded);
    let (first, second) = (first.expect("bed 0"), second.expect("bed 1"));

    // Without arrange mode a press on a bed picks nothing up.
    cx.update_window(handle, |_, _, cx| {
        shell.update(cx, |shell, cx| {
            assert!(!shell.garden_grab(first, rem, cx));
        });
    })
    .expect("no grab");

    // `m` arranges; a bed is carried onto the other and refused, then moved clear.
    cx.update_window(handle, |_, window, cx| {
        window.press("m", cx);
        shell.update(cx, |shell, cx| {
            assert!(shell.garden_grab(first, rem, cx), "arranging picks it up");
            shell.garden_carry(second, rem, cx);
        });
    })
    .expect("carry onto the neighbour");
    let (cells, refused, ..) = view_of(&shell, cx);
    assert_eq!(cells, start, "a bed never enters a taken cell");
    assert!(refused.is_some(), "the refused cell is marked");

    let far = point(first.x + px(20. * dx), first.y + px(20. * dy));
    cx.update_window(handle, |_, _, cx| {
        shell.update(cx, |shell, cx| {
            shell.garden_carry(far, rem, cx);
            assert!(shell.garden_drop(rem, cx));
        });
    })
    .expect("carry clear and drop");
    cx.run_until_parked();
    let (cells, refused, crowded, ..) = view_of(&shell, cx);
    assert_ne!(cells[0], start[0], "the bed moved");
    assert_eq!(cells[1], start[1], "the other bed stayed");
    assert!(refused.is_none() && !crowded);

    // What is on disk is what is on screen, so a reload keeps the arrangement.
    let saved = app_runtime::garden::load(temp.path());
    assert_eq!(saved.get("").copied(), Some(cells[0]));
    assert_eq!(saved.get("folder").copied(), Some(cells[1]));

    // Escape steps back out of arranging and then does nothing: the tab stays open.
    cx.update_window(handle, |_, window, cx| {
        window.press("escape", cx);
        assert!(
            shell.read(cx).garden_selected(),
            "Escape ends arranging first"
        );
        assert!(
            shell
                .read(cx)
                .garden_view()
                .is_some_and(|view| !view.arranging)
        );
        window.press("escape", cx);
        assert!(
            shell.read(cx).garden_selected(),
            "a second Escape leaves the garden open"
        );
    })
    .expect("escape");
}

#[gpui_kit::test]
fn escape_puts_a_carried_bed_back(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rem = f32::from(window.rem_size());
        let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
        window.press("m", cx);
        let (before, grab) = {
            let shell = shell.read(cx);
            let view = shell.garden_view().expect("garden tab");
            (view.cells(), view.bed_point(0, rem).expect("bed 0"))
        };
        shell.update(cx, |shell, cx| {
            assert!(shell.garden_grab(grab, rem, cx));
            let far = point(grab.x + px(20. * dx), grab.y + px(20. * dy));
            shell.garden_carry(far, rem, cx);
        });
        let moved = shell.read(cx).garden_view().expect("garden tab").cells();
        assert_ne!(moved, before, "the bed followed the pointer");
        window.press("escape", cx);
        let shell = shell.read(cx);
        let view = shell.garden_view().expect("garden tab");
        assert_eq!(view.cells(), before, "Escape drops it where it started");
        assert!(view.arranging, "and stays arranging");
    })
    .expect("escape carry");
    assert!(
        app_runtime::garden::load(temp.path()).is_empty(),
        "a cancelled move saves nothing"
    );
}

#[gpui_kit::test]
fn the_time_of_day_command_cycles_and_pins_the_garden_light(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update(|cx| {
        shell.update(cx, |shell, cx| {
            assert_eq!(shell.garden_time, app_runtime::GardenTime::Auto);
            shell.cycle_garden_time(cx);
            assert_eq!(shell.garden_time.as_string(), "dawn");
            // A pinned time is solid: it never reads the clock.
            assert_eq!(
                shell.daylight(),
                super::super::daylight::Daylight::at(6 * 60, 100)
            );
            shell.garden_daylight = 0;
            assert!(!shell.daylight().is_on());
        });
    });
}

#[gpui_kit::test]
fn the_wind_asks_for_frames_only_while_it_moves_the_garden(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();

    let frames = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let counter = frames.clone();
    let _watch = cx.update(|cx| cx.observe(&shell, move |_, _| counter.set(counter.get() + 1)));
    // Render, then whether the wind has a repaint waiting. A window nobody is using does
    // not ask, so the test window is brought to the front first.
    let asks = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.activate_window();
            window.render_frame(cx);
            shell
                .read(cx)
                .garden_view()
                .is_some_and(|view| view.wind_pending())
        })
        .expect("a frame")
    };

    // A window nobody is using keeps its last picture, however hard the wind blows.
    {
        let _gale = garden::TestWind::blow(0.8);
        let pending = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                shell
                    .read(cx)
                    .garden_view()
                    .is_some_and(|view| view.wind_pending())
            })
            .expect("a frame");
        assert!(!pending, "an inactive window does not ask for frames");
    }

    // A still day asks for nothing, however long the clock runs.
    assert!(!asks(cx));
    cx.executor().advance_clock(motion::AMBIENT_FRAME * 10);
    cx.run_until_parked();
    assert!(!asks(cx), "a still garden is never repainted by the wind");

    // A windy one asks for one frame a frame time: a second render while it waits stacks
    // nothing, and when the timer fires the shell repaints and the next render asks again.
    let _gale = garden::TestWind::blow(0.8);
    assert!(asks(cx));
    assert!(asks(cx));
    let before = frames.get();
    cx.executor().advance_clock(motion::AMBIENT_FRAME);
    cx.run_until_parked();
    assert!(frames.get() > before, "the timer repaints the shell");
    // That repaint renders the garden, which asks again: the loop runs while it moves.
    assert!(shell.read_with(cx, |shell, _| {
        shell.garden_view().is_some_and(|view| view.wind_pending())
    }));
    let before = frames.get();
    cx.executor().advance_clock(motion::AMBIENT_FRAME);
    cx.run_until_parked();
    assert!(frames.get() > before, "frame after frame");

    // Switched off in View, or under reduced motion, the air is dead.
    cx.update(|cx| shell.update(cx, |shell, cx| shell.toggle_garden_wind(cx)));
    cx.executor().advance_clock(motion::AMBIENT_FRAME * 4);
    cx.run_until_parked();
    assert!(!asks(cx), "off, the wind does not repaint the garden");
    cx.update(|cx| shell.update(cx, |shell, cx| shell.toggle_garden_wind(cx)));
    cx.update(|cx| cx.set_reduce_motion(true));
    cx.executor().advance_clock(motion::AMBIENT_FRAME * 4);
    cx.run_until_parked();
    assert!(!asks(cx), "reduced motion settles the wind at once");
}

#[gpui_kit::test]
fn the_legend_names_the_wind_and_view_and_the_palette_switch_it(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("garden-legend-toggle", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("garden-legend-wind").label(),
            Some("Wind - Still")
        );
        // The View menu row and the palette command are the same switch.
        assert!(
            shell.read(cx).layout.garden_wind,
            "the wind blows by default"
        );
        shell.update(cx, |shell, cx| shell.toggle_garden_wind(cx));
        window.render_frame(cx);
        assert_eq!(
            window.find("garden-legend-wind").label(),
            Some("Wind - Off")
        );
        assert!(!shell.read(cx).layout.garden_wind);
    })
    .expect("legend wind");
}

#[gpui_kit::test]
fn a_current_garden_is_not_read_again_until_the_vault_changes(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    let visit = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.show_home(window, cx));
            shell.update(cx, |shell, cx| shell.show_garden(window, cx));
        })
        .expect("visit the garden");
        cx.run_until_parked();
        cx.update(|cx| shell.read(cx).garden_load_id)
    };
    let first = visit(cx);
    assert_eq!(first, 1, "the first visit reads the vault");
    cx.update(|cx| {
        let shell = shell.read(cx);
        let view = shell.garden_view().expect("garden tab");
        assert!(matches!(view.state, garden::GardenLoad::Loaded(_)));
        assert!(
            view.laid_out(),
            "the load laid the world out, not the first frame"
        );
    });
    assert_eq!(
        visit(cx),
        first,
        "a return to a current garden reads nothing"
    );

    // A save, rename, delete or change on disk all move the one epoch.
    cx.update(Shell::garden_changed);
    assert_eq!(
        visit(cx),
        first + 1,
        "a changed vault is read on the next visit"
    );
    assert_eq!(visit(cx), first + 1, "and only once");
}

#[gpui_kit::test]
fn a_torn_off_garden_opens_loaded_with_its_view_and_reads_nothing(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.garden_zoom(1.25, None, window, cx));
    })
    .expect("zoom");
    cx.run_until_parked();
    let zoom = cx.update(|cx| shell.read(cx).garden_view().map_or(0., |view| view.zoom));
    assert!(zoom > 1.);

    cx.update_window(handle, |_, window, cx| {
        let index = shell.read(cx).garden_index().expect("garden tab");
        shell.update(cx, |shell, cx| {
            shell.tear_off_tab_by_index(index, false, window, cx);
        });
    })
    .expect("tear off");
    cx.run_until_parked();
    let old = shell.entity_id();
    let (new_handle, new_shell) = cx.update(|cx| {
        Shell::live_windows(cx)
            .into_iter()
            .find(|(_, shell)| shell.entity_id() != old)
            .expect("torn-off shell")
    });
    cx.update_window(new_handle, |_, window, cx| {
        window.render_frame(cx);
        let shell = new_shell.read(cx);
        assert!(shell.garden_selected(), "the new window shows the garden");
        assert_eq!(shell.garden_load_id, 0, "and read nothing to do it");
        let view = shell.garden_view().expect("garden tab");
        assert!(matches!(view.state, garden::GardenLoad::Loaded(_)));
        assert_eq!(view.zoom, zoom, "the zoom travels with the world");
        assert!(
            window.try_find("garden").is_some(),
            "the first frame paints it"
        );
    })
    .expect("torn-off frame");
    assert!(
        cx.update(|cx| shell.read(cx).garden_index().is_none()),
        "the source window no longer holds it"
    );
}

#[gpui_kit::test]
fn new_root_notes_grow_the_root_bed_and_only_the_bed_in_its_way_gives_way(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let fill = |folder: &str, from: usize, to: usize| {
        for k in from..to {
            write(&temp.path().join(folder).join(format!("n{k}.md")), "# n\n");
        }
    };
    // The root and three folders of four notes: 2x2 slabs, arranged a tile apart.
    fill("", 0, 4);
    for folder in ["b", "c", "d"] {
        fill(folder, 0, 4);
    }
    let arranged = std::collections::BTreeMap::from([
        (String::new(), (0, 0)),
        ("b".to_owned(), (3, 0)),
        ("c".to_owned(), (6, 0)),
        ("d".to_owned(), (9, 0)),
    ]);
    app_runtime::garden::save(temp.path(), &arranged).expect("arrangement");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open the garden");
    cx.run_until_parked();
    let cells = |cx: &mut TestAppContext| {
        cx.update(|cx| shell.read(cx).garden_view().expect("garden tab").cells())
    };
    let reload = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.load_garden(window, cx));
        })
        .expect("reload");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("frame");
    };
    // Bed order is the folder order: the root, then b, c, d.
    assert_eq!(
        cells(cx),
        [(0, 0), (3, 0), (6, 0), (9, 0)],
        "arranged, so as arranged"
    );

    // Five more root notes (nine: a 3x3 slab) cover the tile `b` stands on.
    fill("", 4, 9);
    reload(cx);
    let grown = cells(cx);
    assert_eq!(grown[0], (0, 0), "the root bed grew where it was put");
    assert_ne!(grown[1], (3, 0), "`b` gave way");
    assert_eq!(
        &grown[2..],
        &[(6, 0), (9, 0)],
        "`c` and `d` were never in the way"
    );
    assert_eq!(
        app_runtime::garden::load(temp.path()),
        arranged,
        "the file keeps what the user arranged; the room is made on screen only"
    );

    // The notes go again: `b` is back on its own tile.
    for k in 4..9 {
        fs::remove_file(temp.path().join(format!("n{k}.md"))).expect("remove");
    }
    reload(cx);
    assert_eq!(cells(cx), [(0, 0), (3, 0), (6, 0), (9, 0)]);
}
