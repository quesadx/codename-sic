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

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::geom::{HeadShape, Pt, Rect, arrow_head, head_shape, round1};
use crate::hatch::hatch_segments;
use crate::model::{
    ArrowHead, ArrowType, Element, FILL_ALPHA, FontFamily, Id, Kind, PALETTE, Scene, SceneError,
    TRANSPARENT, TextAlign, text_size, wrapped_lines,
};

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
    if index == TRANSPARENT {
        return "none";
    }
    if index == 0
        && let Some(ink) = ink
    {
        return ink;
    }
    PALETTE[usize::from(index).min(PALETTE.len() - 1)]
}

fn stroke_attrs(e: &Element, ink: Option<&str>) -> String {
    let dash = e
        .dash_pattern()
        .map(|(a, b)| format!(" stroke-dasharray=\"{} {}\"", num(a), num(b)))
        .unwrap_or_default();
    format!(
        "stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"{dash}",
        color_at(e.stroke_index(), ink),
        num(e.stroke())
    )
}

fn fill_attrs(e: &Element, ink: Option<&str>) -> String {
    if e.fill && !e.is_hatched() && e.bg_index() != TRANSPARENT {
        format!(
            "fill=\"{}\" fill-opacity=\"{FILL_ALPHA}\"",
            color_at(e.bg_index(), ink)
        )
    } else {
        "fill=\"none\"".to_owned()
    }
}

fn font_family_attr(e: &Element) -> &'static str {
    match e.font_family.unwrap_or(FontFamily::Sans) {
        FontFamily::Sans => "sans-serif",
        FontFamily::Mono => "monospace",
        FontFamily::Serif => "serif",
    }
}

fn opacity_group(e: &Element) -> Option<String> {
    let opacity = e
        .opacity
        .filter(|o| *o < 100)
        .map(|o| format!(" opacity=\"{}\"", num(f32::from(o) / 100.0)));
    let transform = e.rotates().then(|| {
        let c = e.local_bounds().center();
        format!(
            " transform=\"rotate({} {} {})\"",
            num(e.angle.to_degrees()),
            num(c.x),
            num(c.y)
        )
    });
    if opacity.is_none() && transform.is_none() {
        return None;
    }
    Some(format!(
        "<g{}{}>",
        opacity.unwrap_or_default(),
        transform.unwrap_or_default()
    ))
}

/// A closed shape's text, centred in the shape unless aligned otherwise.
fn write_label(out: &mut String, e: &Element) {
    if !e.has_label() {
        return;
    }
    let group = opacity_group(e);
    if let Some(g) = &group {
        let _ = writeln!(out, "{g}");
    }
    let font = e.font();
    let b = e.bounds();
    let lines = wrapped_lines(&e.text, font, (b.w - 8.0).max(font));
    let count = lines.len();
    let c = b.center();
    let top = c.y - count as f32 * font * 1.25 / 2.0;
    let (anchor, x) = match e.text_align.unwrap_or(TextAlign::Center) {
        TextAlign::Left => ("start", b.x),
        TextAlign::Center => ("middle", c.x),
        TextAlign::Right => ("end", b.right()),
    };
    let _ = write!(
        out,
        "<text xml:space=\"preserve\" text-anchor=\"{anchor}\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">",
        font_family_attr(e),
        num(font),
        PALETTE[usize::from(e.stroke_index()).min(PALETTE.len() - 1)]
    );
    let _ = count;
    for (i, line) in lines.iter().enumerate() {
        let y = top + font * 0.95 + i as f32 * font * 1.25;
        let _ = write!(
            out,
            "<tspan x=\"{}\" y=\"{}\">{}</tspan>",
            num(x),
            num(y),
            esc(line)
        );
    }
    out.push_str("</text>\n");
    if group.is_some() {
        out.push_str("</g>\n");
    }
}

fn write_element(out: &mut String, e: &Element) {
    write_shape(out, e, None);
    if e.has_label() {
        write_label(out, e);
    } else if e.has_arrow_label() {
        write_arrow_label(out, e);
    }
}

fn write_arrow_label(out: &mut String, e: &Element) {
    let group = opacity_group(e);
    if let Some(g) = &group {
        let _ = writeln!(out, "{g}");
    }
    let font = e.font();
    let c = e.label_point();
    let lines: Vec<String> = e.text.split('\n').map(str::to_owned).collect();
    let count = lines.len();
    let top = c.y - count as f32 * font * 1.25 / 2.0;
    let w = lines
        .iter()
        .map(|l| text_size(l, font).0)
        .fold(0.0_f32, f32::max);
    let _ = writeln!(
        out,
        "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#ffffff\" stroke=\"none\"/>",
        num(c.x - w / 2.0 - 2.0),
        num(top - 2.0),
        num(w + 4.0),
        num(count as f32 * font * 1.25 + 4.0)
    );
    let _ = write!(
        out,
        "<text xml:space=\"preserve\" text-anchor=\"middle\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\">",
        font_family_attr(e),
        num(font),
        PALETTE[usize::from(e.stroke_index()).min(PALETTE.len() - 1)]
    );
    for (i, line) in lines.iter().enumerate() {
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
    if group.is_some() {
        out.push_str("</g>\n");
    }
}

fn write_shape(out: &mut String, e: &Element, ink: Option<&str>) {
    let group = opacity_group(e);
    if let Some(g) = &group {
        let _ = writeln!(out, "{g}");
    }
    write_shape_inner(out, e, ink);
    if group.is_some() {
        out.push_str("</g>\n");
    }
}

fn write_shape_inner(out: &mut String, e: &Element, ink: Option<&str>) {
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
            if e.head_start.is_none() && e.head_end.is_none() && e.arrow_type == ArrowType::Straight
            {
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
                let _ = writeln!(
                    out,
                    "<path d=\"{d}\" fill=\"none\" {}/>",
                    stroke_attrs(e, ink)
                );
            } else {
                let arrow_points = e.arrow_points();
                if e.arrow_type == ArrowType::Curved && arrow_points.len() >= 2 {
                    let start = e.pts[0];
                    let end = e.pts[e.pts.len() - 1];
                    let ctrl = e.curved_control().unwrap_or(start);
                    let _ = writeln!(
                        out,
                        "<path d=\"M{} {} Q{} {} {} {}\" fill=\"none\" {}/>",
                        num(start.x),
                        num(start.y),
                        num(ctrl.x),
                        num(ctrl.y),
                        num(end.x),
                        num(end.y),
                        stroke_attrs(e, ink)
                    );
                } else {
                    let _ = writeln!(
                        out,
                        "<polyline points=\"{}\" fill=\"none\" {}/>",
                        points(&arrow_points),
                        stroke_attrs(e, ink)
                    );
                }
                if e.pts.len() >= 2 {
                    let n = arrow_points.len();
                    if e.arrow_type == ArrowType::Curved {
                        let start = arrow_points[0];
                        let end = arrow_points[n - 1];
                        let ctrl = e.curved_control().unwrap_or(start);
                        write_head(out, ctrl, end, e, e.head_end_kind(), ink);
                        write_head(out, ctrl, start, e, e.head_start_kind(), ink);
                    } else {
                        write_head(
                            out,
                            arrow_points[n - 2],
                            arrow_points[n - 1],
                            e,
                            e.head_end_kind(),
                            ink,
                        );
                        write_head(
                            out,
                            arrow_points[1],
                            arrow_points[0],
                            e,
                            e.head_start_kind(),
                            ink,
                        );
                    }
                }
            }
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
            let align = e.text_align;
            let (attr, x) = match align {
                None => (String::new(), e.x),
                Some(a) => {
                    let w = text_size(&e.text, font).0;
                    match a {
                        TextAlign::Left => (" text-anchor=\"start\"".to_owned(), e.x),
                        TextAlign::Center => (" text-anchor=\"middle\"".to_owned(), e.x + w / 2.0),
                        TextAlign::Right => (" text-anchor=\"end\"".to_owned(), e.x + w),
                    }
                }
            };
            let _ = write!(
                out,
                "<text xml:space=\"preserve\"{attr} font-family=\"{}\" font-size=\"{}\" fill=\"{}\">",
                font_family_attr(e),
                num(font),
                PALETTE[usize::from(e.stroke_index()).min(PALETTE.len() - 1)]
            );
            for (i, line) in e.text.split('\n').enumerate() {
                // Baseline of the first line sits about 0.95 em below the box top.
                let y = e.y + font * 0.95 + i as f32 * font * 1.25;
                let _ = write!(
                    out,
                    "<tspan x=\"{}\" y=\"{}\">{}</tspan>",
                    num(x),
                    num(y),
                    esc(line)
                );
            }
            out.push_str("</text>\n");
        }
    }
    if e.is_hatched() && e.bg_index() != TRANSPARENT {
        let segs = hatch_segments(e);
        if !segs.is_empty() {
            let mut d = String::new();
            for (i, (a, b)) in segs.iter().enumerate() {
                if i > 0 {
                    d.push(' ');
                }
                let _ = write!(d, "M{} {} L{} {}", num(a.x), num(a.y), num(b.x), num(b.y));
            }
            let _ = writeln!(
                out,
                "<path d=\"{d}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\" stroke-linecap=\"round\"/>",
                color_at(e.bg_index(), ink)
            );
        }
    }
}

fn write_head(
    out: &mut String,
    from: Pt,
    tip: Pt,
    e: &Element,
    head: ArrowHead,
    ink: Option<&str>,
) {
    let color = color_at(e.stroke_index(), ink);
    if color == "none" {
        return;
    }
    match head_shape(from, tip, e.stroke(), head) {
        None => {}
        Some(HeadShape::Open([a, tip, b])) => {
            let _ = writeln!(
                out,
                "<path d=\"M{} {} L{} {} L{} {}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                num(a.x),
                num(a.y),
                num(tip.x),
                num(tip.y),
                num(b.x),
                num(b.y),
                num(e.stroke())
            );
        }
        Some(HeadShape::Triangle([tip, a, b])) => {
            let _ = writeln!(
                out,
                "<polygon points=\"{}\" fill=\"{color}\" stroke=\"none\"/>",
                points(&[tip, a, b])
            );
        }
        Some(HeadShape::Dot(c, r)) => {
            let _ = writeln!(
                out,
                "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{color}\" stroke=\"none\"/>",
                num(c.x),
                num(c.y),
                num(r)
            );
        }
        Some(HeadShape::Bar([a, b])) => {
            let _ = writeln!(
                out,
                "<path d=\"M{} {} L{} {}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
                num(a.x),
                num(a.y),
                num(b.x),
                num(b.y),
                num(e.stroke())
            );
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportBackground {
    White,
    Transparent,
    Theme(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportOptions {
    /// 1x, 2x or 3x for raster export.
    pub scale: u8,
    pub background: ExportBackground,
    /// `Some` exports only these elements.
    pub selection: Option<BTreeSet<Id>>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            scale: 2,
            background: ExportBackground::White,
            selection: None,
        }
    }
}

/// A clean standalone SVG for sharing: no ksic marker, hash or embedded scene.
pub fn to_svg_with(scene: &Scene, options: &ExportOptions) -> String {
    let chosen: Vec<&Element> = scene
        .elements
        .iter()
        .filter(|e| {
            options
                .selection
                .as_ref()
                .is_none_or(|ids| ids.contains(&e.id))
        })
        .map(|e| &**e)
        .collect();
    let page = chosen
        .iter()
        .map(|e| e.painted_bounds())
        .reduce(|a, b| a.union(&b))
        .map(|b| b.inflate(MARGIN))
        .unwrap_or(EMPTY_PAGE);
    let mut body = String::new();
    match &options.background {
        ExportBackground::White => {
            let _ = writeln!(
                body,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#ffffff\"/>",
                num(page.x),
                num(page.y),
                num(page.w),
                num(page.h)
            );
        }
        ExportBackground::Theme(color) => {
            let _ = writeln!(
                body,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>",
                num(page.x),
                num(page.y),
                num(page.w),
                num(page.h),
                esc(color)
            );
        }
        ExportBackground::Transparent => {}
    }
    for e in chosen {
        write_element(&mut body, e);
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" width=\"{}\" height=\"{}\">\n{body}</svg>\n",
        num(page.x),
        num(page.y),
        num(page.w),
        num(page.h),
        num(page.w),
        num(page.h)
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
