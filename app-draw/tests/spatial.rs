//! The spatial index answers exactly what a linear scan would, through adds,
//! removes, in-place edits, restacking, undo/redo and reloads.

use std::sync::Arc;

use app_draw::{Doc, Element, Kind, Pt, Rect, Scene};
use proptest::prelude::*;

fn element() -> impl Strategy<Value = Element> {
    (
        0..7u8,
        (-500i32..500, -500i32..500, 0..800i32, 0..800i32),
    )
        .prop_map(|(kind, (x, y, w, h))| {
            let kind = match kind {
                0 => Kind::Rect,
                1 => Kind::Ellipse,
                2 => Kind::Diamond,
                3 => Kind::Line,
                4 => Kind::Arrow,
                5 => Kind::Path,
                _ => Kind::Text,
            };
            let (x, y) = (x as f32 / 10.0, y as f32 / 10.0);
            match kind {
                Kind::Line | Kind::Arrow | Kind::Path => Element {
                    kind,
                    pts: vec![
                        Pt::new(x, y),
                        Pt::new(x + w as f32 / 10.0, y + h as f32 / 10.0),
                    ],
                    ..Element::default()
                },
                Kind::Text => Element {
                    kind,
                    x,
                    y,
                    text: "t".into(),
                    ..Element::default()
                },
                _ => Element {
                    kind,
                    x,
                    y,
                    w: w as f32 / 10.0,
                    h: h as f32 / 10.0,
                    fill: w % 2 == 0,
                    ..Element::default()
                },
            }
        })
}

#[derive(Clone, Debug)]
enum Op {
    Add(Element),
    Remove(u8),
    Move(usize, f32, f32),
    Reverse,
    Edit(usize, Element),
    Undo,
    Redo,
    Reload,
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        element().prop_map(Op::Add),
        (0..20u8).prop_map(Op::Remove),
        (0..20usize, -50i32..50, -50i32..50)
            .prop_map(|(i, dx, dy)| Op::Move(i, dx as f32 / 4.0, dy as f32 / 4.0)),
        Just(Op::Reverse),
        (0..20usize, element()).prop_map(|(i, e)| Op::Edit(i, e)),
        Just(Op::Undo),
        Just(Op::Redo),
        Just(Op::Reload),
    ]
}

fn rect_strategy() -> impl Strategy<Value = Rect> {
    (-600i32..600, -600i32..600, 0..1500i32, 0..1500i32).prop_map(|(x, y, w, h)| {
        Rect::new(x as f32 / 4.0, y as f32 / 4.0, w as f32 / 4.0, h as f32 / 4.0)
    })
}

fn linear(scene: &Scene, rect: &Rect) -> Vec<usize> {
    scene
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.painted_bounds().intersects(rect))
        .map(|(i, _)| i)
        .collect()
}

fn check(scene: &Scene, rects: &[Rect]) {
    for rect in rects {
        assert_eq!(scene.query(rect), linear(scene, rect), "{rect:?}");
        assert_eq!(scene.visible(rect), linear(scene, rect));
        let p = rect.center();
        let expected = scene
            .elements
            .iter()
            .rev()
            .find(|e| e.hit(p, 2.0))
            .map(|e| e.id);
        assert_eq!(scene.hit(p, 2.0), expected, "hit at {p:?}");
    }
}

proptest! {
    #[test]
    fn query_matches_linear_through_edits(
        initial in prop::collection::vec(element(), 0..25),
        ops in prop::collection::vec(op(), 0..40),
        rects in prop::collection::vec(rect_strategy(), 1..8),
    ) {
        let mut scene = Scene::new();
        for e in initial {
            scene.add(e);
        }
        check(&scene, &rects);

        let mut doc = Doc::new(scene);
        for op in ops {
            match op {
                Op::Add(e) => doc.edit(|s| {
                    s.add(e);
                }),
                Op::Remove(id) => doc.edit(|s| {
                    let ids = s.elements.iter().filter(|e| e.id % 20 == u32::from(id)).map(|e| e.id).collect();
                    s.remove(&ids);
                }),
                Op::Move(i, dx, dy) => doc.edit(|s| {
                    let n = s.elements.len();
                    if n > 0 {
                        let i = i % n;
                        let moved = s.elements[i].translated(dx, dy);
                        *Arc::make_mut(&mut s.elements[i]) = moved;
                    }
                }),
                Op::Reverse => doc.edit(|s| s.elements.reverse()),
                Op::Edit(i, e) => doc.edit(|s| {
                    let n = s.elements.len();
                    if n > 0 {
                        let i = i % n;
                        *Arc::make_mut(&mut s.elements[i]) = e;
                    }
                }),
                Op::Undo => {
                    doc.undo();
                }
                Op::Redo => {
                    doc.redo();
                }
                Op::Reload => {
                    let json = doc.scene.to_json();
                    let back = Scene::from_json(&json).expect("json");
                    let svg = app_draw::to_svg(&doc.scene);
                    let parsed = app_draw::from_svg(&svg).expect("svg");
                    prop_assert_eq!(back.elements.len(), doc.scene.elements.len());
                    prop_assert_eq!(parsed.scene.elements.len(), doc.scene.elements.len());
                    doc = Doc::new(back);
                }
            }
            check(&doc.scene, &rects);
        }
    }
}
