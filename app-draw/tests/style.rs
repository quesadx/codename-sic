//! C2: every style field reaches the SVG markup.

use app_draw::{
    ArrowHead, Dash, Element, FillStyle, FontFamily, Kind, Pt, Scene, TextAlign, hatch_segments,
    to_svg,
};

#[test]
fn style_fields_are_written_to_the_svg() {
    let mut scene = Scene::new();
    scene.add(Element {
        kind: Kind::Rect,
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 80.0,
        color: 1,
        stroke: Some(4),
        bg: Some(2),
        dash: Dash::Dashed,
        opacity: Some(50),
        fill: true,
        fill_style: Some(FillStyle::Hatch),
        ..Element::default()
    });
    scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(0.0, 0.0), Pt::new(100.0, 0.0)],
        color: 3,
        head_start: Some(ArrowHead::Triangle),
        head_end: Some(ArrowHead::Dot),
        ..Element::default()
    });
    scene.add(Element {
        kind: Kind::Arrow,
        pts: vec![Pt::new(0.0, 10.0), Pt::new(100.0, 10.0)],
        color: 3,
        head_end: Some(ArrowHead::Bar),
        ..Element::default()
    });
    scene.add(Element {
        kind: Kind::Text,
        x: 10.0,
        y: 10.0,
        text: "hi".into(),
        color: 0,
        font_family: Some(FontFamily::Mono),
        text_align: Some(TextAlign::Center),
        text_size: Some(3),
        ..Element::default()
    });
    let svg = to_svg(&scene);
    assert!(svg.contains("stroke=\"#1971c2\""), "stroke index: {svg}");
    assert!(svg.contains("stroke-dasharray="), "{svg}");
    assert!(svg.contains("<g opacity=\"0.5\">"), "{svg}");
    assert!(
        svg.contains("stroke=\"#f08c00\" stroke-width=\"1\""),
        "hatch bg: {svg}"
    );
    assert!(svg.contains("<polygon"), "triangle head: {svg}");
    assert!(svg.contains("<circle"), "dot head: {svg}");
    assert!(
        svg.contains("stroke-linecap=\"round\"/>"),
        "bar head: {svg}"
    );
    assert!(svg.contains("font-family=\"monospace\""), "{svg}");
    assert!(svg.contains("text-anchor=\"middle\""), "{svg}");
    assert!(svg.contains("font-size=\"48\""), "{svg}");

    let hatch = Element {
        kind: Kind::Rect,
        w: 60.0,
        h: 40.0,
        fill: true,
        fill_style: Some(FillStyle::CrossHatch),
        ..Element::default()
    };
    assert!(!hatch_segments(&hatch).is_empty());
}
