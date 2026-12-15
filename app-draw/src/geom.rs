//! Points, rectangles and the few geometry helpers the editor and the painter share.

use serde::{Deserialize, Serialize};

/// A point in scene units. Serialises as `[x, y]` rounded to 0.1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f32; 2]", into = "[f32; 2]")]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn dist(self, other: Pt) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

impl From<[f32; 2]> for Pt {
    fn from([x, y]: [f32; 2]) -> Self {
        Self { x, y }
    }
}

impl From<Pt> for [f32; 2] {
    fn from(p: Pt) -> Self {
        [round1(p.x), round1(p.y)]
    }
}

/// Round to one decimal: enough for a drawing, and short in the file.
pub fn round1(v: f32) -> f32 {
    let r = (v * 10.0).round() / 10.0;
    // Avoid writing "-0".
    if r == 0.0 { 0.0 } else { r }
}

/// Round to 0.01 (rotation angles are stored in hundredths of a radian).
pub fn round2(v: f32) -> f32 {
    let r = (v * 100.0).round() / 100.0;
    if r == 0.0 { 0.0 } else { r }
}

/// Rotate `p` around `centre` by `angle` radians (positive turns clockwise on screen).
pub fn rotate_point(p: Pt, centre: Pt, angle: f32) -> Pt {
    if angle == 0.0 {
        return p;
    }
    let (s, c) = angle.sin_cos();
    let (dx, dy) = (p.x - centre.x, p.y - centre.y);
    Pt::new(centre.x + dx * c - dy * s, centre.y + dx * s + dy * c)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// The rectangle spanned by two corners, in either order.
    pub fn from_corners(a: Pt, b: Pt) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }

    pub fn from_points(points: &[Pt]) -> Self {
        let Some(first) = points.first() else {
            return Self::default();
        };
        let (mut min, mut max) = (*first, *first);
        for p in points {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        Self::from_corners(min, max)
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> Pt {
        Pt::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    pub fn contains_rect(&self, other: &Rect) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x <= other.right()
            && other.x <= self.right()
            && self.y <= other.bottom()
            && other.y <= self.bottom()
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    /// Grow by `d` on every side; a negative `d` can leave a negative size, which
    /// contains nothing.
    pub fn inflate(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
}

/// Distance from `p` to the segment `a`-`b`.
pub fn dist_to_segment(p: Pt, a: Pt, b: Pt) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return p.dist(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0);
    p.dist(Pt::new(a.x + t * dx, a.y + t * dy))
}

/// Distance from `p` to a polyline.
pub fn dist_to_polyline(p: Pt, points: &[Pt]) -> f32 {
    match points {
        [] => f32::INFINITY,
        [only] => p.dist(*only),
        _ => points
            .windows(2)
            .map(|w| dist_to_segment(p, w[0], w[1]))
            .fold(f32::INFINITY, f32::min),
    }
}

use crate::model::ArrowHead;

/// The two barbs of an arrowhead whose tip is `tip`, for a line arriving from
/// `from`. Painter and SVG writer both use it, so the two agree.
pub fn arrow_head(from: Pt, tip: Pt, stroke: f32) -> [Pt; 2] {
    let length = 8.0 + 3.0 * stroke;
    let angle = (tip.y - from.y).atan2(tip.x - from.x);
    let spread = 26.0_f32.to_radians();
    let barb = |sign: f32| {
        let a = angle + std::f32::consts::PI + sign * spread;
        Pt::new(tip.x + length * a.cos(), tip.y + length * a.sin())
    };
    [barb(1.0), barb(-1.0)]
}

/// The shape of one arrowhead end, shared by the painter and the SVG writer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HeadShape {
    Open([Pt; 3]),
    Triangle([Pt; 3]),
    Dot(Pt, f32),
    Bar([Pt; 2]),
}

pub fn head_shape(from: Pt, tip: Pt, stroke: f32, head: ArrowHead) -> Option<HeadShape> {
    match head {
        ArrowHead::None => None,
        ArrowHead::Arrow => {
            let [a, b] = arrow_head(from, tip, stroke);
            Some(HeadShape::Open([a, tip, b]))
        }
        ArrowHead::Triangle => {
            let [a, b] = arrow_head(from, tip, stroke);
            Some(HeadShape::Triangle([tip, a, b]))
        }
        ArrowHead::Dot => Some(HeadShape::Dot(tip, 3.0 + 1.5 * stroke)),
        ArrowHead::Bar => {
            let angle = (tip.y - from.y).atan2(tip.x - from.x) + std::f32::consts::FRAC_PI_2;
            let half = 4.0 + 1.5 * stroke;
            Some(HeadShape::Bar([
                Pt::new(tip.x + half * angle.cos(), tip.y + half * angle.sin()),
                Pt::new(tip.x - half * angle.cos(), tip.y - half * angle.sin()),
            ]))
        }
    }
}

/// Ramer-Douglas-Peucker with an explicit stack, so a long stroke cannot overflow it.
pub fn simplify(points: &[Pt], epsilon: f32) -> Vec<Pt> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0, points.len() - 1)];
    while let Some((first, last)) = stack.pop() {
        let mut worst = (0.0, first);
        for i in first + 1..last {
            let d = dist_to_segment(points[i], points[first], points[last]);
            if d > worst.0 {
                worst = (d, i);
            }
        }
        if worst.0 > epsilon {
            keep[worst.1] = true;
            stack.push((first, worst.1));
            stack.push((worst.1, last));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(p, keep)| keep.then_some(*p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_ops() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(5.0, 5.0, 10.0, 10.0);
        assert!(a.intersects(&b));
        assert_eq!(a.union(&b), Rect::new(0.0, 0.0, 15.0, 15.0));
        assert!(a.contains(Pt::new(10.0, 10.0)));
        assert!(!a.inflate(-6.0).contains(Pt::new(5.0, 5.0)));
        assert_eq!(
            Rect::from_corners(Pt::new(4.0, 9.0), Pt::new(1.0, 2.0)),
            Rect::new(1.0, 2.0, 3.0, 7.0)
        );
    }

    #[test]
    fn segment_distance() {
        let (a, b) = (Pt::new(0.0, 0.0), Pt::new(10.0, 0.0));
        assert_eq!(dist_to_segment(Pt::new(5.0, 3.0), a, b), 3.0);
        assert_eq!(dist_to_segment(Pt::new(-3.0, 4.0), a, b), 5.0);
        assert_eq!(dist_to_segment(Pt::new(1.0, 1.0), a, a), 2.0_f32.sqrt());
    }

    #[test]
    fn simplify_keeps_corners_and_drops_the_straight() {
        let line: Vec<Pt> = (0..50).map(|i| Pt::new(i as f32, 0.0)).collect();
        assert_eq!(simplify(&line, 0.1).len(), 2);
        let mut corner = line.clone();
        corner.extend((1..50).map(|i| Pt::new(49.0, i as f32)));
        assert_eq!(simplify(&corner, 0.1).len(), 3);
    }

    #[test]
    fn arrow_head_points_back_from_the_tip() {
        let [a, b] = arrow_head(Pt::new(0.0, 0.0), Pt::new(100.0, 0.0), 3.0);
        assert!(a.x < 100.0 && b.x < 100.0);
        assert!((a.y + b.y).abs() < 1e-3);
    }

    #[test]
    fn round1_has_no_negative_zero() {
        assert_eq!(round1(-0.01).to_bits(), 0.0_f32.to_bits());
        assert_eq!(round1(1.26), 1.3);
    }
}
