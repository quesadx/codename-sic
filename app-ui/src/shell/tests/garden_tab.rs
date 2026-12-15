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
        assert_eq!(command_rows(window), ["Go to garden"]);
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
fn an_empty_garden_ignores_the_arrows_and_escape_still_closes_it(cx: &mut TestAppContext) {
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
            !shell.read(cx).garden_selected(),
            "Escape closes the garden"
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
fn the_garden_legend_folds_away_and_comes_back(cx: &mut TestAppContext) {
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
        assert!(
            window.try_find("garden-legend").is_some(),
            "the legend starts open"
        );
        window.click("garden-legend-toggle", cx);
        window.render_frame(cx);
        assert!(
            shell
                .read(cx)
                .garden_view()
                .is_some_and(|view| view.legend_hidden)
        );
        // Folded, the card is only its button; a press on it is not a click on a plant.
        window.click("garden-legend-toggle", cx);
        window.render_frame(cx);
        assert!(
            shell
                .read(cx)
                .garden_view()
                .is_some_and(|view| !view.legend_hidden)
        );
        assert!(shell.read(cx).garden_selected());
    })
    .expect("garden legend");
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
