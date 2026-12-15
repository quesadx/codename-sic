//! The file: a real SVG that any viewer draws, with the scene embedded so ksic can
//! reopen it exactly. Layout (D-0059):
//!
//! ```text
//! <svg data-ksic="1" data-ksic-h="HASH" xmlns=… viewBox=… width=… height=…>
//! <metadata id="ksic-scene">{scene json}</metadata>
//! BODY            <- hashed; drawn markup
//! </svg>
//! ```
//!
//! The marker comes first so the vault walk can recognise a drawing from the first
//! few hundred bytes. The hash lets ksic notice that another tool edited the markup.

use std::fmt::Write as _;

use crate::geom::{Pt, Rect, arrow_head, round1};
use crate::model::{Element, FILL_ALPHA, Kind, PALETTE, Scene, SceneError};

const MARKER: &str = "data-ksic=\"1\"";
const HASH_ATTR: &str = "data-ksic-h=\"";
const META_OPEN: &str = "<metadata id=\"ksic-scene\">";
const META_CLOSE: &str = "</metadata>";
/// How much of a file `sniff` needs.
const SNIFF_BYTES: usize = 512;
/// Margin around the content, in scene units.
const MARGIN: f32 = 24.0;
const EMPTY_PAGE: Rect = Rect::new(0.0, 0.0, 320.0, 200.0);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// An SVG that ksic did not write; it is never touched.
    #[error("not a ksic drawing")]
    NotDrawing,
    #[error(transparent)]
    Scene(#[from] SceneError),
}

pub struct Parsed {
    pub scene: Scene,
    /// The markup no longer matches the hash: another tool edited the file.
    pub modified_elsewhere: bool,
}

/// Is this the start of a file ksic wrote? `head` is its first bytes.
pub fn sniff(head: &[u8]) -> bool {
    let head = &head[..head.len().min(SNIFF_BYTES)];
    head.windows(MARKER.len()).any(|w| w == MARKER.as_bytes())
}

fn body_hash(body: &str) -> String {
    blake3::hash(body.as_bytes()).to_hex()[..32].to_owned()
}

fn num(v: f32) -> String {
    let v = round1(v);
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v:.1}")
    }
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            // Control characters other than tab and newline are not allowed in XML 1.0.
            c if c.is_control() && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

fn points(points: &[Pt]) -> String {
    let mut out = String::new();
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let _ = write!(out, "{},{}", num(p.x), num(p.y));
    }
    out
}

fn path_data(points: &[Pt]) -> String {
    let mut out = String::new();
    for (i, p) in points.iter().enumerate() {
        let _ = write!(
            out,
            "{}{} {}",
            if i == 0 { "M" } else { " L" },
            num(p.x),
            num(p.y)
        );
    }
    // One point is a dot: a zero-length segment, drawn by the round cap.
    if let [only] = points {
        let _ = write!(out, " L{} {}", num(only.x), num(only.y));
    }
    out
}

fn color_at(index: u8, ink: Option<&str>) -> &str {
    if index == 0
        && let Some(ink) = ink
    {
        return ink;
    }
    PALETTE[usize::from(index).min(PALETTE.len() - 1)]
}

fn stroke_attrs(e: &Element, ink: Option<&str>) -> String {
    format!(
        "stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
        color_at(e.color, ink),
        num(e.stroke())
    )
}

fn fill_attrs(e: &Element, ink: Option<&str>) -> String {
    if e.fill {
        format!(
            "fill=\"{}\" fill-opacity=\"{FILL_ALPHA}\"",
            color_at(e.color, ink)
        )
    } else {
        "fill=\"none\"".to_owned()
    }
}

/// A closed shape's text, centred in the shape.
fn write_label(out: &mut String, e: &Element) {
    if !e.has_label() {
        return;
    }
    let (font, lines) = (e.font(), e.text.split('\n'));
    let count = lines.clone().count();
    let c = e.bounds().center();
    let top = c.y - count as f32 * font * 1.25 / 2.0;
    let _ = write!(
        out,
        "<text xml:space=\"preserve\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"{}\" fill=\"{}\">",
        num(font),
        PALETTE[usize::from(e.color).min(PALETTE.len() - 1)]
    );
    for (i, line) in lines.enumerate() {
        let y = top + font * 0.95 + i as f32 * font * 1.25;
        let _ = write!(
            out,
            "<tspan x=\"{}\" y=\"{}\">{}</tspan>",
            num(c.x),
            num(y),
            esc(line)
        );
    }
    out.push_str("</text>\n");
}

fn write_element(out: &mut String, e: &Element) {
    write_shape(out, e, None);
    write_label(out, e);
}

fn write_shape(out: &mut String, e: &Element, ink: Option<&str>) {
    let b = e.bounds();
    match e.kind {
        Kind::Rect => {
            let radius = e.corner_radius();
            let rounded = if radius > 0.0 {
                format!(" rx=\"{0}\" ry=\"{0}\"", num(radius))
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{rounded} {} {}/>",
                num(b.x),
                num(b.y),
                num(b.w),
                num(b.h),
                fill_attrs(e, ink),
                stroke_attrs(e, ink)
            );
        }
        Kind::Ellipse => {
            let c = b.center();
            let _ = writeln!(
                out,
                "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {} {}/>",
                num(c.x),
                num(c.y),
                num(b.w / 2.0),
                num(b.h / 2.0),
                fill_attrs(e, ink),
                stroke_attrs(e, ink)
            );
        }
        Kind::Diamond => {
            let c = b.center();
            let corners = [
                Pt::new(c.x, b.y),
                Pt::new(b.right(), c.y),
                Pt::new(c.x, b.bottom()),
                Pt::new(b.x, c.y),
            ];
            let _ = writeln!(
                out,
                "<polygon points=\"{}\" {} {}/>",
                points(&corners),
                fill_attrs(e, ink),
                stroke_attrs(e, ink)
            );
        }
        Kind::Line => {
            let _ = writeln!(
                out,
                "<polyline points=\"{}\" fill=\"none\" {}/>",
                points(&e.pts),
                stroke_attrs(e, ink)
            );
        }
        Kind::Arrow => {
            let mut d = path_data(&e.pts);
            if let [.., from, tip] = e.pts.as_slice() {
                let [a, c] = arrow_head(*from, *tip, e.stroke());
                let _ = write!(
                    d,
                    " M{} {} L{} {} L{} {}",
                    num(a.x),
                    num(a.y),
                    num(tip.x),
                    num(tip.y),
                    num(c.x),
                    num(c.y)
                );
            }
            let _ = writeln!(out, "<path d=\"{d}\" fill=\"none\" {}/>", stroke_attrs(e, ink));
        }
        Kind::Path => {
            let _ = writeln!(
                out,
                "<path d=\"{}\" fill=\"none\" {}/>",
                path_data(&e.pts),
                stroke_attrs(e, ink)
            );
        }
        Kind::Text => {
            if e.text.is_empty() {
                return;
            }
            let font = e.font();
            let _ = write!(
                out,
                "<text xml:space=\"preserve\" font-family=\"sans-serif\" font-size=\"{}\" fill=\"{}\">",
                num(font),
                PALETTE[usize::from(e.color).min(PALETTE.len() - 1)]
            );
            for (i, line) in e.text.split('\n').enumerate() {
                // Baseline of the first line sits about 0.95 em below the box top.
                let y = e.y + font * 0.95 + i as f32 * font * 1.25;
                let _ = write!(
                    out,
                    "<tspan x=\"{}\" y=\"{}\">{}</tspan>",
                    num(e.x),
                    num(y),
                    esc(line)
                );
            }
            out.push_str("</text>\n");
        }
    }
}

/// The page: content bounds plus a margin, or a blank default for an empty drawing.
fn page(scene: &Scene) -> Rect {
    match scene.bounds() {
        Some(b) => b.inflate(MARGIN),
        None => EMPTY_PAGE,
    }
}

/// Write the file.
pub fn to_svg(scene: &Scene) -> String {
    let page = page(scene);
    let mut body = String::from("\n");
    let _ = writeln!(
        body,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#ffffff\"/>",
        num(page.x),
        num(page.y),
        num(page.w),
        num(page.h)
    );
    for e in &scene.elements {
        write_element(&mut body, e);
    }
    let hash = body_hash(&body);
    format!(
        "<svg {MARKER} {HASH_ATTR}{hash}\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\">\n{META_OPEN}{}{META_CLOSE}{body}</svg>\n",
        num(page.x),
        num(page.y),
        num(page.w),
        num(page.h),
        num(page.w),
        num(page.h),
        scene.to_json()
    )
}

/// A standalone SVG of one scene region for raster tile rendering: transparent
/// background, no metadata or marker, no text (text stays live), and palette index 0
/// drawn in `ink` because the app uses the theme foreground.
pub fn to_svg_region(scene: &Scene, region: Rect, px_per_unit: f32, ink: &str) -> String {
    let mut body = String::from("\n");
    for i in scene.query(&region) {
        let e = &scene.elements[i];
        if e.kind == Kind::Text {
            continue;
        }
        write_shape(&mut body, e, Some(ink));
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\">\n{body}</svg>\n",
        region.x,
        region.y,
        region.w,
        region.h,
        region.w * px_per_unit,
        region.h * px_per_unit
    )
}

/// Read a file ksic wrote.
pub fn from_svg(text: &str) -> Result<Parsed, ParseError> {
    if !sniff(text.as_bytes()) {
        return Err(ParseError::NotDrawing);
    }
    let open = text
        .find(META_OPEN)
        .ok_or_else(|| SceneError::Damaged("the scene block is missing".to_owned()))?;
    let json_start = open + META_OPEN.len();
    let json_len = text[json_start..]
        .find(META_CLOSE)
        .ok_or_else(|| SceneError::Damaged("the scene block is not closed".to_owned()))?;
    let scene = Scene::from_json(&text[json_start..json_start + json_len])?;

    let body_start = json_start + json_len + META_CLOSE.len();
    let body_end = text.rfind("</svg>").filter(|&end| end >= body_start);
    let stored = text[..json_start.min(1024)]
        .find(HASH_ATTR)
        .map(|at| &text[at + HASH_ATTR.len()..])
        .and_then(|rest| rest.split('"').next());
    let modified_elsewhere = match (body_end, stored) {
        (Some(end), Some(stored)) => body_hash(&text[body_start..end]) != stored,
        _ => true,
    };
    Ok(Parsed {
        scene,
        modified_elsewhere,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Scene {
        let mut scene = Scene::new();
        scene.add(Element {
            kind: Kind::Rect,
            x: 10.0,
            y: 10.0,
            w: 80.0,
            h: 40.0,
            fill: true,
            color: 4,
            ..Element::default()
        });
        scene.add(Element {
            kind: Kind::Arrow,
            pts: vec![Pt::new(90.0, 30.0), Pt::new(200.0, 30.0)],
            ..Element::default()
        });
        scene.add(Element {
            kind: Kind::Text,
            x: 20.0,
            y: 70.0,
            text: "Hello <world> & \"you\"\nsecond".to_owned(),
            ..Element::default()
        });
        scene
    }

    #[test]
    fn writes_a_marked_svg_and_reads_it_back() {
        let scene = sample();
        let svg = to_svg(&scene);
        assert!(svg.starts_with("<svg data-ksic=\"1\" data-ksic-h=\""));
        assert!(sniff(svg.as_bytes()));
        assert!(svg.contains("<polygon") || svg.contains("<rect"));
        let parsed = from_svg(&svg).expect("reads");
        assert!(!parsed.modified_elsewhere);
        assert_eq!(parsed.scene.elements.len(), 3);
        assert_eq!(*parsed.scene.elements[2], *scene.elements[2]);
    }

    #[test]
    fn a_foreign_svg_is_not_ours() {
        let plain = "<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"4\"/></svg>";
        assert!(!sniff(plain.as_bytes()));
        assert_eq!(from_svg(plain).err(), Some(ParseError::NotDrawing));
    }

    #[test]
    fn an_edit_elsewhere_is_noticed() {
        let svg = to_svg(&sample()).replace("</svg>", "<circle r=\"3\"/></svg>");
        assert!(from_svg(&svg).expect("reads").modified_elsewhere);
        // Hand-stripping the hash is also treated as an outside edit.
        let svg = to_svg(&sample()).replace("data-ksic-h", "data-other");
        assert!(from_svg(&svg).expect("reads").modified_elsewhere);
    }

    #[test]
    fn text_is_escaped_in_the_markup() {
        let svg = to_svg(&sample());
        assert!(svg.contains("Hello &lt;world&gt; &amp; &quot;you&quot;"));
        // The only angle brackets inside the metadata block are its own tags.
        let meta = &svg[svg.find(META_OPEN).expect("open") + META_OPEN.len()
            ..svg.find(META_CLOSE).expect("close")];
        assert!(!meta.contains('<'));
    }

    #[test]
    fn empty_drawing_is_a_valid_page() {
        let svg = to_svg(&Scene::new());
        assert!(svg.contains("viewBox=\"0 0 320 200\""));
        assert!(from_svg(&svg).expect("reads").scene.is_empty());
    }

    #[test]
    fn damaged_metadata_is_an_error() {
        let svg = to_svg(&sample()).replace("\"v\":1", "\"v\":");
        assert!(matches!(from_svg(&svg), Err(ParseError::Scene(_))));
    }

    #[test]
    fn a_newer_format_is_refused() {
        let svg = to_svg(&sample()).replace("\"v\":1", "\"v\":9");
        assert_eq!(
            from_svg(&svg).err(),
            Some(ParseError::Scene(SceneError::TooNew(9)))
        );
    }

    #[test]
    fn rounded_boxes_labels_and_bindings_are_in_the_file() {
        let mut scene = Scene::new();
        let a = scene.add(Element {
            kind: Kind::Rect,
            w: 100.0,
            h: 50.0,
            round: true,
            text: "Start <1>\nnext".to_owned(),
            ..Element::default()
        });
        scene.add(Element {
            kind: Kind::Arrow,
            pts: vec![Pt::new(100.0, 25.0), Pt::new(200.0, 25.0)],
            from: Some(a),
            ..Element::default()
        });
        let svg = to_svg(&scene);
        assert!(svg.contains("rx=\"10\" ry=\"10\""), "rounded corners");
        assert!(svg.contains("text-anchor=\"middle\""));
        assert!(svg.contains("Start &lt;1&gt;"));
        let back = from_svg(&svg).expect("reads").scene;
        assert_eq!(*back.elements[0], *scene.elements[0]);
        assert_eq!(back.elements[1].from, Some(a));
        assert!(!from_svg(&svg).expect("reads").modified_elsewhere);
    }
}
