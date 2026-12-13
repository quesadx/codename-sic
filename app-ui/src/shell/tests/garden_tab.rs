use super::*;

#[gpui_kit::test]
fn the_garden_has_no_rail_cell_and_opens_from_the_palette(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("tab-garden").is_none());
        window.press("ctrl-shift-p", cx);
        shell.update(cx, |shell, cx| {
            if let Some(palette) = &shell.palette {
                palette
                    .state
                    .update(cx, |state, cx| state.set_query("garden", window, cx));
            }
        });
        window.render_frame(cx);
        assert_eq!(command_rows(window), ["Open garden"]);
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
