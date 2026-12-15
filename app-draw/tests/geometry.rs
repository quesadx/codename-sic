//! C5: multi-point lines, arrow types, layers, alt-drag, flip, grid, zoom to selection.

use app_draw::{ArrowType, Editor, Element, Kind, Mods, Pt, Request, Scene, Tool, to_svg};

const NONE: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
};

fn rect_at(scene: &mut Scene, x: f32, y: f32, w: f32, h: f32) -> u32 {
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

#[test]
fn click_click_makes_a_multi_point_line_and_enter_finishes() {
    let mut ed = Editor::default();
    ed.set_tool(Tool::Arrow);
    ed.pointer_down(Pt::new(0.0, 0.0), NONE, 1);
    ed.pointer_up(Pt::new(0.0, 0.0), NONE);
    assert!(ed.busy());
    ed.pointer_down(Pt::new(100.0, 0.0), NONE, 1);
    ed.pointer_up(Pt::new(100.0, 0.0), NONE);
    ed.pointer_down(Pt::new(100.0, 80.0), NONE, 1);
    ed.pointer_up(Pt::new(100.0, 80.0), NONE);
    ed.key("enter", NONE);
    assert!(!ed.busy());
    let e = &ed.scene().elements[0];
    assert_eq!(e.kind, Kind::Arrow);
    assert_eq!(e.pts.len(), 3);
    assert_eq!(ed.selection.len(), 1);
    ed.undo();
    assert!(ed.scene().is_empty(), "one undo step removes the line");
}

#[test]
fn drag_creation_still_makes_a_two_point_line() {
    let mut ed = Editor::default();
    ed.set_tool(Tool::Line);
    ed.pointer_down(Pt::new(0.0, 0.0), NONE, 1);
    ed.pointer_move(Pt::new(80.0, 40.0), NONE);
    ed.pointer_up(Pt::new(80.0, 40.0), NONE);
    let e = &ed.scene().elements[0];
    assert_eq!(e.pts.len(), 2);
    assert_eq!(ed.tool, Tool::Select);
}

#[test]
fn arrow_types_and_bend_handle() {
    let mut scene = Scene::new();
    let id = scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(0.0, 0.0), Pt::new(200.0, 0.0)],
        ..Element::default()
    });
    let mut ed = Editor::new(scene);
    ed.selection.insert(id);
    ed.set_arrow_type(ArrowType::Curved);
    let e = ed.scene().get(id).expect("arrow");
    assert_eq!(e.arrow_type, ArrowType::Curved);
    let ctrl = e.curved_control().expect("control");
    assert!(e.arrow_points().len() > 2);
    assert!(
        ed.handles()
            .iter()
            .any(|(h, _)| *h == app_draw::Handle::Bend)
    );
    // Drag the bend handle.
    ed.pointer_down(ctrl, NONE, 1);
    ed.pointer_move(Pt::new(100.0, 80.0), NONE);
    ed.pointer_up(Pt::new(100.0, 80.0), NONE);
    assert_eq!(
        ed.scene().get(id).expect("arrow").bend,
        Some(Pt::new(100.0, 80.0))
    );
    let svg = to_svg(ed.scene());
    assert!(svg.contains(" Q"), "curved SVG path: {svg}");

    // Elbow: orthogonal segments, at most two bends.
    ed.set_arrow_type(ArrowType::Elbow);
    let pts = ed.scene().get(id).expect("arrow").arrow_points();
    assert!(pts.len() >= 3 && pts.len() <= 4, "{pts:?}");
    for w in pts.windows(2) {
        assert!(w[0].x == w[1].x || w[0].y == w[1].y, "orthogonal: {pts:?}");
    }
}

#[test]
fn bound_elbow_reflows_when_its_shape_moves() {
    let mut scene = Scene::new();
    let a = rect_at(&mut scene, 0.0, 0.0, 40.0, 40.0);
    let b = rect_at(&mut scene, 200.0, 100.0, 40.0, 40.0);
    let arrow = scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(40.0, 20.0), Pt::new(200.0, 120.0)],
        from: Some(a),
        to: Some(b),
        arrow_type: ArrowType::Elbow,
        ..Element::default()
    });
    let mut ed = Editor::new(scene);
    let before = ed.scene().get(arrow).expect("arrow").arrow_points();
    // Drag b right by 60.
    ed.pointer_down(Pt::new(220.0, 120.0), NONE, 1);
    ed.pointer_move(Pt::new(280.0, 120.0), NONE);
    ed.pointer_up(Pt::new(280.0, 120.0), NONE);
    let after = ed.scene().get(arrow).expect("arrow").arrow_points();
    assert_ne!(before, after);
    assert_eq!(after.last().map(|p| p.x), Some(260.0));
}

#[test]
fn layers_move_one_step_and_keys_keep_front_and_back() {
    let mut scene = Scene::new();
    let a = rect_at(&mut scene, 0.0, 0.0, 10.0, 10.0);
    let b = rect_at(&mut scene, 20.0, 0.0, 10.0, 10.0);
    let c = rect_at(&mut scene, 40.0, 0.0, 10.0, 10.0);
    let mut ed = Editor::new(scene);
    ed.selection.insert(a);
    ed.restack_step(true);
    let order: Vec<u32> = ed.scene().elements.iter().map(|e| e.id).collect();
    assert_eq!(order, [b, a, c]);
    ed.restack_step(true);
    let order: Vec<u32> = ed.scene().elements.iter().map(|e| e.id).collect();
    assert_eq!(order, [b, c, a]);
    ed.key(
        "]",
        Mods {
            shift: false,
            ctrl: true,
            alt: false,
        },
    );
    assert_eq!(ed.scene().elements[2].id, a);
    ed.key(
        "[",
        Mods {
            shift: true,
            ctrl: true,
            alt: false,
        },
    );
    assert_eq!(ed.scene().elements[0].id, a);
}

#[test]
fn alt_drag_duplicates_while_dragging_in_one_step() {
    let mut scene = Scene::new();
    rect_at(&mut scene, 0.0, 0.0, 80.0, 60.0);
    let mut ed = Editor::new(scene);
    ed.pointer_down(Pt::new(30.0, 30.0), NONE, 1);
    ed.pointer_up(Pt::new(30.0, 30.0), NONE);
    let alt = Mods {
        shift: false,
        ctrl: false,
        alt: true,
    };
    ed.pointer_down(Pt::new(30.0, 30.0), alt, 1);
    ed.pointer_move(Pt::new(80.0, 30.0), alt);
    ed.pointer_up(Pt::new(80.0, 30.0), alt);
    assert_eq!(ed.scene().elements.len(), 2);
    let xs: Vec<f32> = ed.scene().elements.iter().map(|e| e.x).collect();
    assert!(xs.contains(&0.0), "original stays: {xs:?}");
    assert!(xs.iter().any(|x| *x > 40.0), "copy moved: {xs:?}");
    ed.undo();
    assert_eq!(ed.scene().elements.len(), 1, "one undo step");
}

#[test]
fn flip_mirrors_points_and_boxes() {
    let mut scene = Scene::new();
    let r = rect_at(&mut scene, 0.0, 0.0, 40.0, 20.0);
    let l = scene.add(Element {
        kind: Kind::Line,
        pts: vec![Pt::new(0.0, 10.0), Pt::new(100.0, 10.0)],
        ..Element::default()
    });
    let mut ed = Editor::new(scene);
    ed.select_all();
    ed.key(
        "h",
        Mods {
            shift: true,
            ctrl: false,
            alt: false,
        },
    );
    assert_eq!(ed.scene().get(r).expect("rect").x, 60.0);
    let pts = &ed.scene().get(l).expect("line").pts;
    assert_eq!(pts[0].x, 100.0);
    assert_eq!(pts[1].x, 0.0);
    assert_eq!(pts[0].y, 10.0);
    ed.key(
        "v",
        Mods {
            shift: true,
            ctrl: false,
            alt: false,
        },
    );
    assert_eq!(ed.scene().get(r).expect("rect").y, 0.0);
}

#[test]
fn grid_toggles_persists_and_snaps_point_drags() {
    let mut ed = Editor::default();
    ed.key(
        "'",
        Mods {
            shift: false,
            ctrl: true,
            alt: false,
        },
    );
    assert!(ed.scene().grid);
    let svg = to_svg(ed.scene());
    assert!(svg.contains("\"grid\":true"), "{svg}");
    let parsed = app_draw::from_svg(&svg).expect("reads");
    assert!(parsed.scene.grid);
    // A rectangle drag snaps its corners to the 20-unit grid.
    ed.set_tool(Tool::Rect);
    ed.pointer_down(Pt::new(13.0, 27.0), NONE, 1);
    ed.pointer_move(Pt::new(107.0, 83.0), NONE);
    ed.pointer_up(Pt::new(107.0, 83.0), NONE);
    let e = &ed.scene().elements[0];
    assert_eq!(
        (e.x % 20.0, e.y % 20.0, e.w % 20.0, e.h % 20.0),
        (0.0, 0.0, 0.0, 0.0)
    );
}

#[test]
fn zoom_to_selection_key_and_view() {
    let mut scene = Scene::new();
    rect_at(&mut scene, 0.0, 0.0, 40.0, 40.0);
    let mut ed = Editor::new(scene);
    ed.select_all();
    assert_eq!(
        ed.key(
            "2",
            Mods {
                shift: true,
                ctrl: false,
                alt: false
            }
        ),
        app_draw::Keyed::Request(Request::ZoomSelection)
    );
    ed.zoom_to_selection(Pt::new(800.0, 600.0));
    assert!(ed.view.zoom > 1.0);
    let centre = ed.view.to_screen(Pt::new(20.0, 20.0));
    assert!((centre.x - 400.0).abs() < 1.0 && (centre.y - 300.0).abs() < 1.0);
}
