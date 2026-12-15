//! A4: region SVGs for raster tiles.

use app_draw::{Element, Kind, Rect, Scene, to_svg_region};

#[test]
fn region_svg_is_standalone_transparent_and_ink_overridden() {
    let mut scene = Scene::new();
    scene.add(Element {
        kind: Kind::Rect,
        x: 10.0,
        y: 20.0,
        w: 30.0,
        h: 40.0,
        color: 0,
        fill: true,
        ..Element::default()
    });
    scene.add(Element {
        kind: Kind::Text,
        x: 10.0,
        y: 20.0,
        text: "not in tiles".into(),
        ..Element::default()
    });
    scene.add(Element {
        kind: Kind::Ellipse,
        x: 1000.0,
        y: 1000.0,
        w: 20.0,
        h: 20.0,
        color: 1,
        ..Element::default()
    });
    let region = Rect::new(0.0, 0.0, 100.0, 100.0);
    let svg = to_svg_region(&scene, region, 2.0, "#abcdef");
    assert!(svg.contains("viewBox=\"0 0 100 100\""), "{svg}");
    assert!(svg.contains("width=\"200\""), "{svg}");
    assert!(svg.contains("height=\"200\""), "{svg}");
    assert!(!svg.contains("<metadata"), "{svg}");
    assert!(!svg.contains("data-ksic"), "{svg}");
    assert!(!svg.contains("<text"), "{svg}");
    assert!(!svg.contains("not in tiles"), "{svg}");
    assert!(!svg.contains("1000"), "outside region culled: {svg}");
    assert!(svg.contains("stroke=\"#abcdef\""), "{svg}");
    assert!(svg.contains("fill=\"#abcdef\" fill-opacity"), "{svg}");
    assert!(!svg.contains("#1e1e1e"), "{svg}");
    assert!(!svg.contains("#ffffff"), "transparent background: {svg}");
}
