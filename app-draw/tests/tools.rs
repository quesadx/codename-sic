//! C1: hand tool, eraser, clipboard encode/paste and zoom keys.

use std::collections::BTreeSet;

use app_draw::{CLIPBOARD_PREFIX, Editor, Element, Kind, Mods, Pt, Request, Scene, Tool};

fn rect(scene: &mut Scene, x: f32, y: f32, w: f32, h: f32) -> u32 {
    scene.add(Element {
        kind: Kind::Rect,
        x,
        y,
        w,
        h,
        fill: true,
        ..Element::default()
    })
}

const NONE: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
};

#[test]
fn hand_tool_drags_the_page_and_keys_select_it() {
    let mut ed = Editor::default();
    assert!(matches!(ed.key("h", NONE), app_draw::Keyed::Handled));
    assert_eq!(ed.tool, Tool::Hand);
    ed.pointer_down(Pt::new(100.0, 100.0), NONE, 1);
    assert!(ed.pointer_move(Pt::new(130.0, 150.0), NONE));
    ed.pointer_up(Pt::new(130.0, 150.0), NONE);
    assert_eq!(ed.view.origin, Pt::new(-30.0, -50.0));
}

#[test]
fn eraser_deletes_marks_and_unbinds_arrows_in_one_step() {
    let mut scene = Scene::new();
    let a = rect(&mut scene, 0.0, 0.0, 60.0, 40.0);
    let b = rect(&mut scene, 200.0, 0.0, 60.0, 40.0);
    let arrow = scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(60.0, 20.0), Pt::new(200.0, 20.0)],
        from: Some(a),
        to: Some(b),
        ..Element::default()
    });
    let mut ed = Editor::new(scene);
    assert!(matches!(ed.key("e", NONE), app_draw::Keyed::Handled));
    assert!(matches!(ed.key("0", NONE), app_draw::Keyed::Handled));
    assert_eq!(ed.tool, Tool::Eraser);
    ed.pointer_down(Pt::new(30.0, 20.0), NONE, 1);
    assert!(ed.erasing.contains(&a));
    ed.pointer_move(Pt::new(35.0, 22.0), NONE);
    ed.pointer_up(Pt::new(35.0, 22.0), NONE);
    assert!(ed.scene().get(a).is_none());
    let arrow_now = ed.scene().get(arrow).expect("arrow stays");
    assert_eq!(arrow_now.from, None);
    assert_eq!(arrow_now.to, Some(b));
    assert!(ed.erasing.is_empty());
    ed.undo();
    assert!(ed.scene().get(a).is_some());
    assert_eq!(ed.scene().get(arrow).expect("arrow").from, Some(a));
}

#[test]
fn erase_method_deletes_as_one_step() {
    let mut scene = Scene::new();
    let a = rect(&mut scene, 0.0, 0.0, 10.0, 10.0);
    let b = rect(&mut scene, 50.0, 0.0, 10.0, 10.0);
    let mut ed = Editor::new(scene);
    ed.erase(&BTreeSet::from([a, b]));
    assert!(ed.scene().is_empty());
    ed.undo();
    assert_eq!(ed.scene().elements.len(), 2);
}

#[test]
fn clipboard_round_trips_and_paste_remaps_ids_groups_and_bindings() {
    let mut scene = Scene::new();
    let a = rect(&mut scene, 0.0, 0.0, 60.0, 40.0);
    let b = rect(&mut scene, 100.0, 0.0, 60.0, 40.0);
    scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(60.0, 20.0), Pt::new(100.0, 20.0)],
        from: Some(a),
        to: Some(b),
        ..Element::default()
    });
    {
        let mut s = scene.clone();
        for e in &mut s.elements {
            if e.id == a || e.id == b {
                std::sync::Arc::make_mut(e).group = Some(a);
            }
        }
        scene = s;
    }
    let mut ed = Editor::new(scene);
    ed.select_all();
    let text = ed.copy_selection().expect("clipboard text");
    assert!(text.starts_with(CLIPBOARD_PREFIX));

    // Paste in the same drawing: new ids, group of its own, arrow follows the copies.
    assert!(ed.paste_text(&text, None, false));
    assert_eq!(ed.scene().elements.len(), 6);
    let copies: Vec<&Element> = ed
        .scene()
        .elements
        .iter()
        .filter(|e| ed.selection.contains(&e.id))
        .map(|e| &**e)
        .collect();
    assert_eq!(copies.len(), 3);
    let (ca, cb) = (copies[0].id, copies[1].id);
    let copied_arrow = copies[2];
    assert_ne!(ca, a);
    assert_eq!(copies[0].group, copies[1].group);
    assert_ne!(copies[0].group, Some(a));
    assert_eq!(copied_arrow.from, Some(ca));
    assert_eq!(copied_arrow.to, Some(cb));
    assert_eq!(copies[0].x, 16.0, "offset paste");

    // Paste in place into another drawing: coordinates preserved, fresh ids.
    let mut other = Editor::new(Scene::new());
    assert!(other.paste_text(&text, None, true));
    assert_eq!(other.scene().elements.len(), 3);
    assert_eq!(other.scene().elements[0].x, 0.0);
    assert_eq!(
        other.scene().elements[0].group,
        other.scene().elements[1].group
    );
    assert_eq!(
        other.scene().elements[2].from,
        Some(other.scene().elements[0].id)
    );
    assert_eq!(
        other.scene().elements[2].to,
        Some(other.scene().elements[1].id)
    );

    // Paste at a pointer: the selection's bounds centre lands on it.
    let mut at = Editor::new(Scene::new());
    assert!(at.paste_text(&text, Some(Pt::new(500.0, 400.0)), false));
    let bounds = at.selection_bounds().expect("bounds");
    assert_eq!(bounds.center(), Pt::new(500.0, 400.0));
}

#[test]
fn clipboard_plain_text_cut_and_bad_data() {
    let mut ed = Editor::default();
    assert!(ed.paste_text("hello\n", Some(Pt::new(10.0, 20.0)), false));
    let e = &ed.scene().elements[0];
    assert_eq!(e.kind, Kind::Text);
    assert_eq!(e.text, "hello");
    assert_eq!((e.x, e.y), (10.0, 20.0));
    assert!(!ed.paste_text("ksic-draw:not json", None, false));
    assert!(!ed.paste_text("   ", None, false));

    let text = ed.cut_selection().expect("cut");
    assert!(text.contains("hello"));
    assert!(ed.scene().is_empty());
    ed.undo();
    assert_eq!(ed.scene().elements.len(), 1);
}

#[test]
fn zoom_keys_return_requests() {
    let mut ed = Editor::default();
    assert_eq!(ed.key("=", NONE), app_draw::Keyed::Request(Request::ZoomIn));
    assert_eq!(
        ed.key("-", NONE),
        app_draw::Keyed::Request(Request::ZoomOut)
    );
    assert_eq!(
        ed.key(
            "0",
            Mods {
                shift: true,
                ctrl: false,
                alt: false,
            }
        ),
        app_draw::Keyed::Request(Request::ZoomReset)
    );
    assert!(matches!(ed.key("0", NONE), app_draw::Keyed::Handled));
    assert_eq!(ed.tool, Tool::Eraser);
}
