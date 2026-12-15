//! C6: rotation maths, handles, local-frame resize, AABB bounds and SVG transform.

use app_draw::{Editor, Element, Handle, Kind, Mods, Pt, Scene, rotate_point, to_svg};
use proptest::prelude::*;

const NONE: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
};

fn rect(x: f32, y: f32, w: f32, h: f32, angle: f32) -> Element {
    Element {
        kind: Kind::Rect,
        x,
        y,
        w,
        h,
        fill: true,
        angle,
        ..Element::default()
    }
}

proptest! {
    #[test]
    fn rotate_then_inverse_is_identity(
        x in -1000.0f32..1000.0,
        y in -1000.0f32..1000.0,
        cx in -1000.0f32..1000.0,
        cy in -1000.0f32..1000.0,
        angle in -10.0f32..10.0,
    ) {
        let p = Pt::new(x, y);
        let c = Pt::new(cx, cy);
        let back = rotate_point(rotate_point(p, c, angle), c, -angle);
        prop_assert!((back.x - p.x).abs() < 1e-3, "{back:?} vs {p:?}");
        prop_assert!((back.y - p.y).abs() < 1e-3, "{back:?} vs {p:?}");
    }
}

#[test]
fn bounds_are_the_axis_aligned_box_around_the_rotated_shape() {
    let e = rect(0.0, 0.0, 100.0, 20.0, std::f32::consts::FRAC_PI_2);
    let b = e.bounds();
    assert!((b.w - 20.0).abs() < 0.01, "{b:?}");
    assert!((b.h - 100.0).abs() < 0.01, "{b:?}");
    // Hit-testing works in the local frame.
    assert!(e.hit(Pt::new(50.0, 55.0), 1.0));
    assert!(!e.hit(Pt::new(5.0, 5.0), 1.0));
    // Boundary toward a point to the right leaves the rotated top/bottom edge.
    let p = e.boundary_toward(Pt::new(200.0, 10.0));
    assert!((p.x - 60.0).abs() < 0.01, "{p:?}");
}

#[test]
fn rotate_selection_and_inverse_restore_position() {
    let mut scene = Scene::new();
    scene.add(rect(0.0, 0.0, 100.0, 40.0, 0.0));
    scene.add(Element {
        kind: Kind::Line,
        pts: vec![Pt::new(0.0, 0.0), Pt::new(100.0, 40.0)],
        ..Element::default()
    });
    let mut ed = Editor::new(scene);
    ed.select_all();
    ed.rotate_selection(0.5);
    let boxed = &ed.scene().elements[0];
    assert_eq!(boxed.angle, 0.5);
    let line = &ed.scene().elements[1];
    assert_eq!(line.angle, 0.0, "lines rotate by transforming their points");
    assert_ne!(line.pts[1], Pt::new(100.0, 40.0));
    ed.rotate_selection(-0.5);
    let boxed = &ed.scene().elements[0];
    assert!((boxed.x).abs() < 1e-3 && (boxed.y).abs() < 1e-3);
    assert_eq!(boxed.angle, 0.0);
    let line = &ed.scene().elements[1];
    assert!((line.pts[0].x).abs() < 1e-3 && (line.pts[1].y - 40.0).abs() < 1e-3);
}

#[test]
fn rotation_handle_drag_and_shift_snap() {
    let mut scene = Scene::new();
    scene.add(rect(0.0, 0.0, 100.0, 40.0, 0.0));
    let mut ed = Editor::new(scene);
    ed.select_all();
    let handle = ed
        .handles()
        .into_iter()
        .find(|(h, _)| *h == Handle::Rotate)
        .expect("rotation handle")
        .1;
    assert_eq!(handle, Pt::new(50.0, -28.0));
    // Drag a quarter turn clockwise.
    ed.pointer_down(handle, NONE, 1);
    ed.pointer_move(Pt::new(110.0, 20.0), NONE);
    ed.pointer_up(Pt::new(110.0, 20.0), NONE);
    let angle = ed.scene().elements[0].angle;
    assert!((angle - 1.57).abs() < 0.02, "{angle}");
    ed.undo();
    assert_eq!(ed.scene().elements[0].angle, 0.0);
    // Shift snaps to 15 degrees.
    let shift = Mods {
        shift: true,
        ctrl: false,
        alt: false,
    };
    ed.pointer_down(handle, shift, 1);
    ed.pointer_move(Pt::new(100.0, 27.0), shift);
    ed.pointer_up(Pt::new(100.0, 27.0), shift);
    let angle = ed.scene().elements[0].angle;
    let step = 15.0_f32.to_radians();
    assert!(
        ((angle / step).round() * step - angle).abs() < 0.02,
        "{angle}"
    );
}

#[test]
fn resize_in_the_local_frame_keeps_the_opposite_corner() {
    let angle = 0.5_f32;
    let mut scene = Scene::new();
    scene.add(rect(0.0, 0.0, 100.0, 40.0, angle));
    let mut ed = Editor::new(scene);
    ed.select_all();
    let e_handle = ed
        .handles()
        .into_iter()
        .find(|(h, _)| *h == Handle::E)
        .expect("east handle")
        .1;
    let before = ed.scene().elements[0].clone();
    let c0 = before.local_bounds().center();
    let west_before = rotate_point(Pt::new(before.x, before.y + before.h / 2.0), c0, angle);
    // Drag the east handle 20 units along the rotated x axis.
    let dir = Pt::new(angle.cos(), angle.sin());
    let target = Pt::new(e_handle.x + dir.x * 20.0, e_handle.y + dir.y * 20.0);
    ed.pointer_down(e_handle, NONE, 1);
    ed.pointer_move(target, NONE);
    ed.pointer_up(target, NONE);
    let after = ed.scene().elements[0].clone();
    assert!((after.w - 120.0).abs() < 0.5, "{after:?}");
    assert!((after.h - 40.0).abs() < 0.01);
    assert_eq!(after.angle, angle);
    let c1 = after.local_bounds().center();
    let west_after = rotate_point(Pt::new(after.x, after.y + after.h / 2.0), c1, angle);
    assert!(
        (west_after.x - west_before.x).abs() < 0.01,
        "{west_after:?} {west_before:?}"
    );
    assert!((west_after.y - west_before.y).abs() < 0.01);
}

#[test]
fn svg_carries_the_rotation_transform() {
    let mut scene = Scene::new();
    scene.add(rect(0.0, 0.0, 100.0, 40.0, std::f32::consts::FRAC_PI_2));
    let svg = to_svg(&scene);
    assert!(svg.contains("rotate(90 50 20)"), "{svg}");
    let parsed = app_draw::from_svg(&svg).expect("reads");
    assert!((parsed.scene.elements[0].angle - 1.57).abs() < 0.001);
}
