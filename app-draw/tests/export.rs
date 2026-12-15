//! C7: clean SVG export with options.

use std::collections::BTreeSet;

use app_draw::{Element, ExportBackground, ExportOptions, Kind, Scene, to_svg_with};

#[test]
fn clean_export_has_no_marker_and_honours_options() {
    let mut scene = Scene::new();
    let a = scene.add(Element {
        kind: Kind::Rect,
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 50.0,
        ..Element::default()
    });
    scene.add(Element {
        kind: Kind::Ellipse,
        x: 200.0,
        y: 0.0,
        w: 60.0,
        h: 60.0,
        ..Element::default()
    });
    let all = to_svg_with(&scene, &ExportOptions::default());
    assert!(all.starts_with("<svg xmlns"), "{all}");
    assert!(!all.contains("data-ksic"));
    assert!(!all.contains("<metadata"));
    assert!(all.contains("fill=\"#ffffff\""));
    assert!(all.contains("<rect") && all.contains("<ellipse"));
    assert!(all.contains("viewBox=\"-24.8 -24.8 309.5 109.5\""), "{all}");

    let selected = ExportOptions {
        scale: 3,
        background: ExportBackground::Transparent,
        selection: Some(BTreeSet::from([a])),
    };
    let one = to_svg_with(&scene, &selected);
    assert!(!one.contains("<ellipse"), "{one}");
    assert!(!one.contains("#ffffff"), "transparent: {one}");
    let theme = to_svg_with(
        &scene,
        &ExportOptions {
            background: ExportBackground::Theme("#101010".into()),
            ..ExportOptions::default()
        },
    );
    assert!(theme.contains("fill=\"#101010\""));
}
