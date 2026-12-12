use super::*;

#[gpui_kit::test]
fn the_rail_opens_the_garden(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("tab-garden", cx);
    })
    .expect("garden rail cell");
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("tab-garden").selected(), Some(true));
        assert_eq!(window.find("tab-notes").selected(), Some(false));
        assert_eq!(shell.read(cx).pane, SidebarPane::Garden);
        assert!(shell.read(cx).is_dashboard_open());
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
