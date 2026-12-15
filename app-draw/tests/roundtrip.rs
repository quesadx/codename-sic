//! Any scene survives a write and a read, and the file is always well-formed enough
//! for the reader to find its own metadata.

use app_draw::{
    ArrowHead, ArrowType, Dash, Element, FillStyle, FontFamily, Kind, Pt, Scene, TextAlign,
    from_svg, sniff, to_svg,
};
use proptest::prelude::*;

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        Just(Kind::Rect),
        Just(Kind::Ellipse),
        Just(Kind::Diamond),
        Just(Kind::Line),
        Just(Kind::Arrow),
        Just(Kind::Path),
        Just(Kind::Text),
    ]
}

// Coordinates on a 0.1 grid, as the file stores them, so equality is exact.
fn coord() -> impl Strategy<Value = f32> {
    (-100_000i32..100_000).prop_map(|n| n as f32 / 10.0)
}

fn opt_head() -> impl Strategy<Value = Option<ArrowHead>> {
    prop_oneof![
        Just(None),
        Just(Some(ArrowHead::None)),
        Just(Some(ArrowHead::Arrow)),
        Just(Some(ArrowHead::Triangle)),
        Just(Some(ArrowHead::Dot)),
        Just(Some(ArrowHead::Bar)),
    ]
}

fn element() -> impl Strategy<Value = Element> {
    (
        kind(),
        (coord(), coord(), 0..5000i32, 0..5000i32),
        prop::collection::vec((coord(), coord()), 2..12),
        // Anything printable, including the characters XML and our own format care about.
        "[ -~\u{e9}\u{4e2d}\n<>&\"'\\\\]{1,40}",
        (0u8..14, 0u8..3, any::<bool>()),
        (
            0u8..14,
            0u8..14,
            0u8..3,
            0u8..11,
            0u8..2,
            opt_head(),
            opt_head(),
            0u8..3,
            0u8..3,
            0u8..4,
            0u8..3,
            (
                prop::option::of((coord(), coord())),
                (-314i32..314).prop_map(|n| n as f32 / 100.0),
            ),
        ),
    )
        .prop_map(
            |(
                kind,
                (x, y, w, h),
                pts,
                text,
                (color, size, fill),
                (
                    stroke,
                    bg,
                    dash,
                    opacity,
                    fill_style,
                    head_start,
                    head_end,
                    family,
                    align,
                    text_size,
                    arrow_type,
                    (bend, angle),
                ),
            )| {
                let mut e = Element {
                    kind,
                    color,
                    size,
                    fill,
                    stroke: (stroke != color).then_some(stroke),
                    bg: (bg != stroke).then_some(bg),
                    dash: match dash {
                        0 => Dash::Solid,
                        1 => Dash::Dashed,
                        _ => Dash::Dotted,
                    },
                    opacity: (opacity > 0).then_some(opacity * 10),
                    fill_style: match fill_style {
                        0 => None,
                        1 => Some(FillStyle::Hatch),
                        _ => Some(FillStyle::CrossHatch),
                    },
                    head_start,
                    head_end,
                    font_family: match family {
                        0 => None,
                        1 => Some(FontFamily::Mono),
                        _ => Some(FontFamily::Serif),
                    },
                    text_align: match align {
                        0 => None,
                        1 => Some(TextAlign::Left),
                        2 => Some(TextAlign::Center),
                        _ => Some(TextAlign::Right),
                    },
                    text_size: (text_size > 0).then_some(text_size),
                    arrow_type: match arrow_type {
                        0 => ArrowType::Straight,
                        1 => ArrowType::Curved,
                        _ => ArrowType::Elbow,
                    },
                    bend: bend.map(|(x, y)| Pt::new(x, y)),
                    angle: if matches!(
                        kind,
                        Kind::Rect | Kind::Ellipse | Kind::Diamond | Kind::Text
                    ) {
                        angle
                    } else {
                        0.0
                    },
                    ..Element::default()
                };
                match kind {
                    Kind::Line | Kind::Arrow | Kind::Path => {
                        e.pts = pts.into_iter().map(|(x, y)| Pt::new(x, y)).collect();
                    }
                    Kind::Text => {
                        (e.x, e.y) = (x, y);
                        e.text = text;
                    }
                    _ => {
                        (e.x, e.y, e.w, e.h) = (x, y, w as f32 / 10.0, h as f32 / 10.0);
                        e.fill = fill;
                        // Labels and rounded corners are stored on any box.
                        e.round = !fill;
                        e.group = fill.then_some(u32::from(color) + 1);
                        if w % 2 == 0 {
                            e.text = text;
                        }
                    }
                }
                e
            },
        )
}

proptest! {
    #[test]
    fn a_scene_survives_a_save_and_a_load(elements in prop::collection::vec(element(), 0..40)) {
        let mut scene = Scene::new();
        for e in elements {
            scene.add(e);
        }
        let svg = to_svg(&scene);
        prop_assert!(sniff(svg.as_bytes()));
        // The file is one XML document: its metadata holds no markup of its own.
        let open = svg.find("<metadata").expect("metadata");
        let inner = open + svg[open..].find('>').expect("tag end") + 1;
        let close = svg.find("</metadata>").expect("metadata end");
        prop_assert!(!svg[inner..close].contains('<'));
        let parsed = from_svg(&svg).expect("reads");
        prop_assert!(!parsed.modified_elsewhere);
        prop_assert_eq!(parsed.scene.elements.len(), scene.elements.len());
        for (a, b) in parsed.scene.elements.iter().zip(&scene.elements) {
            prop_assert_eq!(&**a, &**b);
        }
        // Writing what was read changes nothing.
        prop_assert_eq!(to_svg(&parsed.scene), svg);
    }

    #[test]
    fn reading_arbitrary_text_never_panics(text in ".{0,300}") {
        let _ = from_svg(&text);
        let _ = from_svg(&format!("<svg data-ksic=\"1\">{text}"));
        let _ = from_svg(&format!("<svg data-ksic=\"1\"><metadata id=\"ksic-scene\">{text}</metadata></svg>"));
    }
}

#[test]
fn legacy_fixture_is_written_byte_identically() {
    let text = include_str!("fixtures/legacy.svg");
    let parsed = from_svg(text).expect("fixture reads");
    assert!(!parsed.modified_elsewhere);
    assert_eq!(
        to_svg(&parsed.scene),
        text,
        "old files must not change on save"
    );
}

#[test]
fn showcase_fixture_round_trips_byte_identically() {
    let text = include_str!("fixtures/showcase.svg");
    let parsed = from_svg(text).expect("showcase reads");
    assert!(!parsed.modified_elsewhere);
    assert_eq!(to_svg(&parsed.scene), text);
}
