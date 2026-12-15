//! C4: wrapped labels, arrow labels and knockout, text requests.

use app_draw::{Editor, Element, Kind, Mods, Pt, Request, Scene, to_svg, wrapped_lines};

const NONE: Mods = Mods {
    shift: false,
    ctrl: false,
    alt: false,
};

#[test]
fn labels_wrap_within_the_shape_width() {
    let lines = wrapped_lines("one two three four five six", 22.0, 120.0);
    assert!(lines.len() > 1, "{lines:?}");
    for line in &lines {
        assert!(line.chars().count() <= 10, "{line:?}");
    }
    assert_eq!(lines.join(" "), "one two three four five six");
    assert_eq!(wrapped_lines("a\nb", 16.0, 200.0), ["a", "b"]);
}

#[test]
fn arrow_labels_are_centred_on_the_midpoint_and_knocked_out() {
    let mut scene = Scene::new();
    let id = scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(0.0, 0.0), Pt::new(240.0, 0.0)],
        text: "edge".into(),
        color: 0,
        ..Element::default()
    });
    let e = scene.get(id).expect("arrow");
    assert!(e.has_arrow_label());
    assert_eq!(e.label_point(), Pt::new(120.0, 0.0));
    let svg = to_svg(&scene);
    assert!(svg.contains("<rect x="), "knockout rect: {svg}");
    assert!(svg.contains("fill=\"#ffffff\""), "knockout fill: {svg}");
    assert!(svg.contains(">edge</tspan>"), "{svg}");
    assert!(svg.contains("text-anchor=\"middle\""), "{svg}");
}

#[test]
fn enter_or_double_click_edits_an_arrow_label() {
    let mut scene = Scene::new();
    let id = scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(0.0, 0.0), Pt::new(200.0, 0.0)],
        ..Element::default()
    });
    let mut ed = Editor::new(scene);
    ed.selection.insert(id);
    assert_eq!(
        ed.key("enter", NONE),
        app_draw::Keyed::Request(Request::EditText(id))
    );
    ed.finish_text(id, "flow");
    assert_eq!(ed.scene().get(id).expect("arrow").text, "flow");
    // Double-clicking the line also edits it.
    let mut ed2 = Editor::new(ed.scene().clone());
    let req = ed2.pointer_down(Pt::new(100.0, 0.0), NONE, 2);
    assert_eq!(req, Some(Request::EditText(id)));
}
