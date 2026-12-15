//! Hatch and cross-hatch lines shared by the painter and the SVG writer.

use crate::geom::{Pt, Rect};
use crate::model::{Element, FillStyle, HATCH_SPACING, Kind};

/// Line segments of a hatch fill clipped to the element's box shape, in scene units.
pub fn hatch_segments(e: &Element) -> Vec<(Pt, Pt)> {
    if !e.is_hatched() || !e.is_boxy() {
        return Vec::new();
    }
    let b = e.bounds();
    if b.w <= 0.0 || b.h <= 0.0 {
        return Vec::new();
    }
    let step = HATCH_SPACING * std::f32::consts::SQRT_2;
    let mut out = Vec::new();
    let family = |d: Pt, min: f32, max: f32, out: &mut Vec<(Pt, Pt)>| {
        let start = (min / step).floor() * step;
        let mut c = start;
        // shortcut: very large shapes cap hatch detail at 4,000 lines, upgrade if a
        // real drawing needs full density on huge boxes.
        while c <= max && out.len() < 4000 {
            let p0 = Pt::new(0.0, c);
            if let Some((a, z)) = clip(e, b, p0, d) {
                out.push((a, z));
            }
            c += step;
        }
    };
    family(
        Pt::new(1.0, 1.0),
        b.y - b.right(),
        b.bottom() - b.x,
        &mut out,
    );
    if matches!(e.fill_style, Some(FillStyle::CrossHatch)) {
        family(
            Pt::new(1.0, -1.0),
            b.x + b.y,
            b.right() + b.bottom(),
            &mut out,
        );
    }
    out
}

fn clip(e: &Element, b: Rect, p0: Pt, d: Pt) -> Option<(Pt, Pt)> {
    let mut lo = f32::NEG_INFINITY;
    let mut hi = f32::INFINITY;
    match e.kind {
        Kind::Ellipse => {
            let (rx, ry) = (b.w / 2.0, b.h / 2.0);
            if rx <= 0.0 || ry <= 0.0 {
                return None;
            }
            let c = b.center();
            let (px, py) = (p0.x - c.x, p0.y - c.y);
            let a = (d.x / rx).powi(2) + (d.y / ry).powi(2);
            let bb = 2.0 * (px * d.x / (rx * rx) + py * d.y / (ry * ry));
            let cc = (px / rx).powi(2) + (py / ry).powi(2) - 1.0;
            let disc = bb * bb - 4.0 * a * cc;
            if disc < 0.0 || a == 0.0 {
                return None;
            }
            let root = disc.sqrt();
            lo = (-bb - root) / (2.0 * a);
            hi = (-bb + root) / (2.0 * a);
        }
        Kind::Rect | Kind::Diamond => {
            let c = b.center();
            let pts: Vec<Pt> = if e.kind == Kind::Rect {
                vec![
                    Pt::new(b.x, b.y),
                    Pt::new(b.right(), b.y),
                    Pt::new(b.right(), b.bottom()),
                    Pt::new(b.x, b.bottom()),
                ]
            } else {
                vec![
                    Pt::new(c.x, b.y),
                    Pt::new(b.right(), c.y),
                    Pt::new(c.x, b.bottom()),
                    Pt::new(b.x, c.y),
                ]
            };
            let area: f32 = (0..pts.len())
                .map(|i| {
                    let a = pts[i];
                    let z = pts[(i + 1) % pts.len()];
                    a.x * z.y - z.x * a.y
                })
                .sum();
            let sign = if area >= 0.0 { 1.0 } else { -1.0 };
            for i in 0..pts.len() {
                let a = pts[i];
                let z = pts[(i + 1) % pts.len()];
                let edge = Pt::new(z.x - a.x, z.y - a.y);
                let side = |p: Pt| sign * (edge.x * (p.y - a.y) - edge.y * (p.x - a.x));
                let v0 = side(p0);
                let vd = sign * (edge.x * d.y - edge.y * d.x);
                if vd == 0.0 {
                    if v0 < 0.0 {
                        return None;
                    }
                } else if vd > 0.0 {
                    lo = lo.max(-v0 / vd);
                } else {
                    hi = hi.min(-v0 / vd);
                }
            }
        }
        _ => return None,
    }
    if lo < hi {
        Some((
            Pt::new(p0.x + d.x * lo, p0.y + d.y * lo),
            Pt::new(p0.x + d.x * hi, p0.y + d.y * hi),
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Element;

    #[test]
    fn hatch_lines_stay_inside_the_shape() {
        let e = Element {
            kind: Kind::Rect,
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 80.0,
            fill: true,
            fill_style: Some(FillStyle::Hatch),
            ..Element::default()
        };
        let segs = hatch_segments(&e);
        assert!(!segs.is_empty());
        for (a, b) in &segs {
            assert!(
                a.x >= -0.01 && a.x <= 100.01 && a.y >= -0.01 && a.y <= 80.01,
                "{a:?}"
            );
            assert!((a.y - a.x) - (b.y - b.x) < 0.01);
        }
        let cross = Element {
            fill_style: Some(FillStyle::CrossHatch),
            ..e
        };
        assert!(hatch_segments(&cross).len() > segs.len());
        let ellipse = Element {
            kind: Kind::Ellipse,
            fill: true,
            fill_style: Some(FillStyle::Hatch),
            w: 80.0,
            h: 80.0,
            ..Element::default()
        };
        assert!(!hatch_segments(&ellipse).is_empty());
        let off = Element {
            fill: false,
            ..ellipse
        };
        assert!(hatch_segments(&off).is_empty());
    }
}
