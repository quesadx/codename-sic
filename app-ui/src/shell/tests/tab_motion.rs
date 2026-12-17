//! Tab strip, split pane and tab drop motion on the one figure (M50-001).

use super::*;
use crate::shell::strip::Slot;

/// The fixture vault with three note tabs open, in strip order: alpha, zeta and
/// folder/beta. The new tabs have faded in by the time it returns.
fn open_three(cx: &mut TestAppContext) -> (TempDir, AnyWindowHandle, Entity<Shell>) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
            shell.open_note("folder/beta.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open tabs");
    cx.run_until_parked();
    step(handle, &shell, cx);
    cx.executor().advance_clock(motion::ENTER);
    step(handle, &shell, cx);
    (temp, handle, shell)
}

/// Read the shell without a window, so tests can assert its state.
fn state<R>(cx: &mut TestAppContext, shell: &Entity<Shell>, read: impl FnOnce(&Shell) -> R) -> R {
    cx.update(|cx| read(shell.read(cx)))
}

/// Render one frame of the shell, notifying it first so the strip re-plans.
fn step(handle: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
    })
    .expect("render frame");
}

/// Where the strip tab with this path sits, in window pixels.
fn tab_left(handle: AnyWindowHandle, path: &'static str, cx: &mut TestAppContext) -> f32 {
    cx.update_window(handle, |_, window, _| {
        let bounds = window.within("tab-strip").find_by_label(path).bounds();
        f32::from(bounds.left())
    })
    .expect("tab bounds")
}

/// The split pane's left edge, and the content area's left, right and centre.
fn pane_and_content(handle: AnyWindowHandle, cx: &mut TestAppContext) -> (f32, [f32; 3]) {
    cx.update_window(handle, |_, window, _| {
        let pane = window.find("pane-split").bounds();
        let content = window.find("content-panes").bounds();
        (
            f32::from(pane.left()),
            [
                f32::from(content.left()),
                f32::from(content.right()),
                f32::from(content.center().x),
            ],
        )
    })
    .expect("pane bounds")
}

/// Drag zeta from the strip to the right edge, which splits it.
fn split_zeta_right(handle: AnyWindowHandle, cx: &mut TestAppContext) {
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
}

/// The plan as keys, with `ghost` standing for a collapsing slot.
fn plan_keys(shell: &Shell) -> Vec<String> {
    shell
        .strip_motion
        .plan
        .iter()
        .map(|slot| match slot {
            Slot::Tab { key, .. } => key.clone(),
            Slot::Ghost { .. } => "ghost".to_owned(),
        })
        .collect()
}

fn has_ghost(shell: &Shell) -> bool {
    shell
        .strip_motion
        .plan
        .iter()
        .any(|slot| matches!(slot, Slot::Ghost { .. }))
}

#[gpui_kit::test]
fn closing_a_tab_holds_its_slot_then_the_tabs_after_it_slide_over(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_three(cx);
    let zeta = tab_left(handle, "zeta.md", cx);
    let beta = tab_left(handle, "folder/beta.md", cx);

    cx.update_window(handle, |_, window, cx| {
        window.click("tab-close:zeta.md", cx);
    })
    .expect("close zeta");
    // The collapsing slot still holds zeta's width, so beta has not moved yet.
    let held = tab_left(handle, "folder/beta.md", cx);
    assert!(
        (held - beta).abs() < 0.5,
        "beta holds still: {held} vs {beta}"
    );
    assert!(
        state(cx, &shell, has_ghost),
        "a collapsing slot follows the close"
    );

    cx.executor().advance_clock(motion::ENTER / 2);
    step(handle, &shell, cx);
    let mid = tab_left(handle, "folder/beta.md", cx);
    assert!(
        mid < beta - 1. && mid > zeta + 1.,
        "beta slides partway into the gap: zeta {zeta}, mid {mid}, start {beta}"
    );

    cx.executor().advance_clock(motion::ENTER);
    step(handle, &shell, cx);
    let end = tab_left(handle, "folder/beta.md", cx);
    assert!(
        (end - zeta).abs() < 0.5,
        "beta lands where zeta was: {end} vs {zeta}"
    );
    assert_eq!(
        state(cx, &shell, plan_keys),
        ["note:alpha.md", "note:folder/beta.md"]
    );
}

#[gpui_kit::test]
fn a_new_tab_fades_in_and_a_replaced_note_stays_instant(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_three(cx);
    write(&temp.path().join("gamma.md"), "gamma");
    write(&temp.path().join("newer.md"), "newer");
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("gamma.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open gamma");
    step(handle, &shell, cx);
    let fading = state(cx, &shell, |shell| {
        shell.strip_motion.plan.iter().any(|slot| {
            matches!(
                slot,
                Slot::Tab { key, enter: Some(enter), .. }
                    if key.as_str() == "note:gamma.md" && enter.grow.is_none()
            )
        })
    });
    assert!(fading, "a new tab fades in at its own width");

    // Opening another note in the active tab replaces it in place: nothing moves.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("newer.md".to_owned(), OpenMode::Replace, window, cx);
        });
    })
    .expect("replace gamma");
    step(handle, &shell, cx);
    state(cx, &shell, |shell| {
        assert!(!has_ghost(shell), "a replaced tab does not collapse");
        assert!(
            shell
                .strip_motion
                .plan
                .iter()
                .all(|slot| matches!(slot, Slot::Tab { enter: None, .. })),
            "a replaced tab does not fade"
        );
    });
}

#[gpui_kit::test]
fn a_split_pane_slides_in_from_its_edge_while_the_main_pane_gives_way(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_three(cx);
    split_zeta_right(handle, cx);

    let (start, [_, right, centre]) = pane_and_content(handle, cx);
    assert!(
        start >= right - 1.,
        "the pane starts off the content's right edge"
    );

    cx.executor().advance_clock(motion::ENTER / 2);
    step(handle, &shell, cx);
    let (mid, _) = pane_and_content(handle, cx);
    assert!(
        mid < right - 1. && mid > centre + 1.,
        "the pane is partway in at mid-figure: {mid} between {centre} and {right}"
    );

    cx.executor().advance_clock(motion::ENTER);
    step(handle, &shell, cx);
    let (end, _) = pane_and_content(handle, cx);
    assert!(
        (end - centre).abs() < 1.,
        "the pane rests at half the content width: {end} vs {centre}"
    );
}

#[gpui_kit::test]
fn closing_the_split_keeps_its_tab_until_the_pane_has_closed(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_three(cx);
    split_zeta_right(handle, cx);
    cx.executor().advance_clock(motion::ENTER);
    cx.update_window(handle, |_, window, cx| {
        window.click("split-tab-close", cx);
    })
    .expect("close the split tab");
    assert!(
        state(cx, &shell, |shell| shell.split.is_some()),
        "the pane stays while it closes"
    );
    assert_eq!(state(cx, &shell, |shell| shell.tabs.len()), 3);

    cx.executor().advance_clock(motion::ENTER);
    step(handle, &shell, cx);
    state(cx, &shell, |shell| {
        assert!(shell.split.is_none(), "the pane is gone");
        assert_eq!(shell.tabs.len(), 2, "the tab is closed");
    });
}

#[gpui_kit::test]
fn moving_a_split_tab_back_grows_it_into_the_strip_as_the_pane_closes(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_three(cx);
    split_zeta_right(handle, cx);
    cx.executor().advance_clock(motion::ENTER);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.unsplit(window, cx));
    })
    .expect("unsplit");
    step(handle, &shell, cx);
    let growing = state(cx, &shell, |shell| {
        shell.split.is_some()
            && shell.strip_motion.plan.iter().any(|slot| {
                matches!(
                    slot,
                    Slot::Tab { key, enter: Some(enter), .. }
                        if key.as_str() == "note:zeta.md" && enter.grow.is_some()
                )
            })
    });
    assert!(
        growing,
        "the pane stays while the tab grows back into the strip"
    );

    cx.executor().advance_clock(motion::ENTER);
    step(handle, &shell, cx);
    state(cx, &shell, |shell| {
        assert!(shell.split.is_none(), "the pane has closed");
        assert_eq!(shell.selected, Some(1), "zeta is selected in the strip");
    });
}

#[gpui_kit::test]
fn reduced_motion_closes_a_tab_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_temp, handle, shell) = open_three(cx);
    cx.update_window(handle, |_, window, cx| {
        window.click("tab-close:zeta.md", cx);
    })
    .expect("close zeta");
    step(handle, &shell, cx);
    state(cx, &shell, |shell| {
        assert_eq!(plan_keys(shell), ["note:alpha.md", "note:folder/beta.md"]);
        assert!(!has_ghost(shell), "no slot is left mid-figure");
    });
}
