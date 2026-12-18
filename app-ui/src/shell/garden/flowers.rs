//! The flower: one construction for every kind, lit from the upper left like the trees
//! and the pines.
//!
//! A head is its silhouette, a lit copy of it pushed toward the light and an eye. The
//! three kinds differ in the silhouette and nothing else, so they read as one family:
//! a rose is five rounded lobes, a lily a slim six-point star, a sunflower a ring of ten
//! petals round a dark disc. A stem is a tapered shape that scales with the world, and a
//! leaf a pointed oval that rises from it. Every piece is a handful of corners: paint
//! cost follows vertices, so far-off heads shed their detail first.

use super::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

/// Where the light comes from: the upper left, as a unit vector (y grows down).
const LIGHT: (f32, f32) = (-0.64, -0.77);

/// The outline of a head: lobes round it, or points out of it, and how the light picks
/// it out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Outline {
    /// `lobes` rounded petals; `depth` is how far a valley dips, as a share of the
    /// radius (0 is a circle). A rounded head is lit by a copy of itself, `lit` as big
    /// and pushed `lift` (a share of the radius) toward the light.
    Scallop {
        lobes: usize,
        depth: f32,
        lit: f32,
        lift: f32,
    },
    /// `points` pointed petals; `valley` is how deep between two tips the outline
    /// dips, as a share of the radius (1 is a circle). A pointed head is lit petal by
    /// petal: the ones that face the light.
    Star { points: usize, valley: f32 },
}

impl Outline {
    /// How many corners the outline has: a scallop gets four to a lobe up close and two
    /// from afar.
    pub(super) fn corners(self, rich: bool) -> usize {
        match self {
            Self::Scallop { lobes, .. } => lobes * if rich { 4 } else { 2 },
            Self::Star { points, .. } => points * 2,
        }
    }

    /// Corner `i` of `n`, as an offset from the centre. The first lobe or point is at
    /// the top.
    pub(super) fn corner(self, i: usize, n: usize, r: f32) -> (f32, f32) {
        let (angle, radius) = match self {
            Self::Scallop { lobes, depth, .. } => {
                let per = n / lobes;
                // A valley, then up to the tip and back down: tips at the top of a lobe.
                let k = (i % per) as f32 / per as f32;
                let angle = -FRAC_PI_2 - PI / lobes as f32 + TAU * i as f32 / n as f32;
                (angle, 1. - depth * (1. + (TAU * k).cos()))
            }
            Self::Star { points, valley } => {
                let angle = -FRAC_PI_2 + PI * i as f32 / points as f32;
                (angle, if i.is_multiple_of(2) { 1. } else { valley })
            }
        };
        (r * radius * angle.cos(), r * radius * angle.sin())
    }

    /// The radius of the deepest valley, as a share of the radius.
    #[cfg(test)]
    pub(super) fn valley(self) -> f32 {
        match self {
            Self::Scallop { depth, .. } => 1. - 2. * depth,
            Self::Star { valley, .. } => valley,
        }
    }
}

/// Whether a petal whose tip points along `angle` faces the light.
fn faces_light(angle: f32) -> bool {
    angle.cos() * LIGHT.0 + angle.sin() * LIGHT.1 > 0.3
}

/// The petals of a `points`-pointed star that face the light, which are one run round
/// it: the first of them and how many. `None` if none or all do.
fn lit_run(points: usize) -> Option<(usize, usize)> {
    let lit =
        |petal: usize| faces_light(-FRAC_PI_2 + TAU * (petal % points) as f32 / points as f32);
    let count = (0..points).filter(|&petal| lit(petal)).count();
    let first = (0..points).find(|&petal| lit(petal) && !lit(petal + points - 1))?;
    (count > 0 && count < points).then_some((first, count))
}

/// What makes a kind of head itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    pub(super) outline: Outline,
    /// The eye: its radius, its corners and where it sits (shares of the radius).
    pub(super) eye: f32,
    pub(super) eye_sides: usize,
    pub(super) eye_at: (f32, f32),
}

impl Kind {
    pub(super) fn shape(self) -> Shape {
        match self {
            // Puffy rounded lobes, a lit rosette of the same lobes inside, a small eye.
            Self::Rose => Shape {
                outline: Outline::Scallop {
                    lobes: 5,
                    depth: 0.2,
                    lit: 0.66,
                    lift: 0.16,
                },
                eye: 0.3,
                eye_sides: 6,
                eye_at: (0.03, 0.05),
            },
            // A slim star: long pointed petals and a tiny eye.
            Self::Lily => Shape {
                outline: Outline::Star {
                    points: 6,
                    valley: 0.36,
                },
                eye: 0.2,
                eye_sides: 6,
                eye_at: (0., 0.),
            },
            // A spiky ring round a big dark disc.
            Self::Sunflower => Shape {
                outline: Outline::Star {
                    points: 10,
                    valley: 0.62,
                },
                eye: 0.46,
                eye_sides: 8,
                eye_at: (0., 0.),
            },
        }
    }
}

/// A head's three tones, one batch each: the petals, the lit copy and the eye.
pub(super) struct HeadPaths {
    petals: PathBuilder,
    lit: PathBuilder,
    eye: PathBuilder,
}

impl HeadPaths {
    pub(super) fn new() -> Self {
        Self {
            petals: PathBuilder::fill(),
            lit: PathBuilder::fill(),
            eye: PathBuilder::fill(),
        }
    }

    /// The paths with the colour each is painted in, given the petals' colour.
    pub(super) fn tones(self, petals: Hsla) -> [(PathBuilder, Hsla); 3] {
        [
            (self.petals, petals),
            (self.lit, lit_tone(petals)),
            (self.eye, deep_tone(petals)),
        ]
    }
}

/// `color` lifted toward the light: a touch lighter and a touch paler.
pub(super) fn lit_tone(color: Hsla) -> Hsla {
    Hsla {
        s: color.s * 0.92,
        l: (color.l + 0.08).min(0.97),
        ..color
    }
}

/// `color` in shade: darker and less saturated, so a yellow turns to a seed head's brown.
/// A share of its lightness, not a fixed step, so a light theme's darker flowers do not
/// go black.
pub(super) fn deep_tone(color: Hsla) -> Hsla {
    Hsla {
        s: color.s * 0.72,
        l: color.l * 0.6,
        ..color
    }
}

/// A leaf on the lit side of the stem: lighter, in its own colour.
pub(super) fn lit_leaf_tone(color: Hsla) -> Hsla {
    Hsla {
        l: (color.l + 0.07).min(0.97),
        ..color
    }
}

/// Smaller than this the head is a plain diamond; smaller than [`RICH`] it keeps its
/// silhouette and eye and sheds the lit copy.
const SMALLEST: f32 = 3.2;
const RICH: f32 = 5.4;

/// A kind's head in corners of a unit radius, built once: every head of the kind is
/// these, scaled and moved. The trigonometry is not redone for every head of every
/// frame.
pub(super) struct Tables {
    /// The silhouette from afar (`[0]`) and up close (`[1]`).
    pub(super) petals: [Vec<(f32, f32)>; 2],
    /// The lit copy, or the fan of lit petals, already pushed toward the light.
    pub(super) lit: Vec<(f32, f32)>,
    pub(super) eye: Vec<(f32, f32)>,
}

impl Shape {
    fn tables(self) -> Tables {
        let outline = |rich: bool| {
            let n = self.outline.corners(rich);
            (0..n)
                .map(|i| self.outline.corner(i, n, 1.))
                .collect::<Vec<_>>()
        };
        let lit = match self.outline {
            // The lit rosette is half as finely drawn: it is a quarter of the head.
            Outline::Scallop {
                lobes, lit, lift, ..
            } => (0..lobes * 2)
                .map(|i| {
                    let (x, y) = self.outline.corner(i, lobes * 2, lit);
                    (x + LIGHT.0 * lift, y + LIGHT.1 * lift)
                })
                .collect(),
            // The petals that face the light are one run: a fan from the centre over the
            // valley before the first, round every tip, to the valley after the last,
            // laid over the petals already painted.
            Outline::Star { points, .. } => {
                lit_run(points).map_or_else(Vec::new, |(first, count)| {
                    let n = points * 2;
                    std::iter::once((0., 0.))
                        .chain(
                            (0..2 * count + 1)
                                .map(|k| self.outline.corner((2 * first + n + k - 1) % n, n, 1.)),
                        )
                        .collect()
                })
            }
        };
        let eye = (0..self.eye_sides)
            .map(|i| {
                let angle = -FRAC_PI_2 + TAU * i as f32 / self.eye_sides as f32;
                (
                    self.eye_at.0 + self.eye * angle.cos(),
                    self.eye_at.1 + self.eye * angle.sin(),
                )
            })
            .collect();
        Tables {
            petals: [outline(false), outline(true)],
            lit,
            eye,
        }
    }
}

/// The three kinds' tables, built on first use.
pub(super) fn tables(kind: Kind) -> &'static Tables {
    static TABLES: OnceLock<[Tables; 3]> = OnceLock::new();
    &TABLES.get_or_init(|| Kind::ALL.map(|kind| kind.shape().tables()))[kind as usize]
}

/// A plain diamond: what a head too small for a shape is.
const DIAMOND: [(f32, f32); 4] = [(0., -1.), (1., 0.), (0., 1.), (-1., 0.)];

/// Add a flower head of radius `r` centred on `at`. Path commands, not polygons, so a
/// head allocates nothing.
pub(super) fn paint_head(
    paths: &mut HeadPaths,
    kind: Kind,
    at: (f32, f32),
    r: f32,
    p: &impl Fn(f32, f32) -> Point<Pixels>,
) {
    if r < SMALLEST {
        corners(&mut paths.petals, &DIAMOND, at, r, p);
        return;
    }
    let tables = tables(kind);
    let rich = r >= RICH;
    corners(
        &mut paths.petals,
        &tables.petals[usize::from(rich)],
        at,
        r,
        p,
    );
    if rich {
        corners(&mut paths.lit, &tables.lit, at, r, p);
    }
    corners(&mut paths.eye, &tables.eye, at, r, p);
}

/// A closed polygon of unit corners, scaled by `r` and moved to `(x, y)`.
fn corners(
    path: &mut PathBuilder,
    unit: &[(f32, f32)],
    (x, y): (f32, f32),
    r: f32,
    p: &impl Fn(f32, f32) -> Point<Pixels>,
) {
    let Some((first, rest)) = unit.split_first() else {
        return;
    };
    path.move_to(p(x + first.0 * r, y + first.1 * r));
    for &(dx, dy) in rest {
        path.line_to(p(x + dx * r, y + dy * r));
    }
    path.close();
}

/// The point `t` of the way up a stem (0 at the foot, 1 at the tip): its lean's curve and
/// the wind's bend. Leaves hang from this same point, so they move with the stem.
pub(super) fn stem_point(
    (x, base): (f32, f32),
    top: f32,
    lean: f32,
    bend: (f32, f32),
    t: f32,
) -> (f32, f32) {
    (
        x + lean * (0.8 * t * (1. - t) + t * t) + bend.0 * t * t,
        base + (top - base) * t + bend.1 * t * t,
    )
}

/// The six corners of a tapered stem: the old lean's curve sampled at its foot, middle and
/// tip, each as wide as `half_base` to `half_tip` allows. Up the left side, down the right.
/// `bend` is the wind's push on the tip, sideways and down; it grows with the square of the
/// way up, so the foot stays rooted and the tip moves most.
pub(super) fn stem_corners(
    foot: (f32, f32),
    top: f32,
    lean: f32,
    bend: (f32, f32),
    (half_base, half_tip): (f32, f32),
) -> [(f32, f32); 6] {
    let at = |t: f32| {
        let (x, y) = stem_point(foot, top, lean, bend, t);
        (x, y, half_base + (half_tip - half_base) * t)
    };
    let [a, b, c] = [at(0.), at(0.5), at(1.)];
    [
        (a.0 - a.2, a.1),
        (b.0 - b.2, b.1),
        (c.0 - c.2, c.1),
        (c.0 + c.2, c.1),
        (b.0 + b.2, b.1),
        (a.0 + a.2, a.1),
    ]
}

/// A tapered stem that scales with the world and ends in a point a head can sit on.
pub(super) fn stem(
    path: &mut PathBuilder,
    foot: (f32, f32),
    top: f32,
    lean: f32,
    bend: (f32, f32),
    half: (f32, f32),
    p: &impl Fn(f32, f32) -> Point<Pixels>,
) {
    let corners = stem_corners(foot, top, lean, bend, half);
    polygon(path, &corners.map(|(x, y)| p(x, y)));
}

/// The six corners of a leaf: a pointed oval from the stem at `(x, y)` out to one `side`
/// (-1 left, 1 right) and up by `rise` radians, `length` long and `width` across at its
/// fullest. The first corner is the foot, the fourth the tip.
pub(super) fn leaf_corners(
    (x, y): (f32, f32),
    side: f32,
    (length, width): (f32, f32),
    rise: f32,
) -> [(f32, f32); 6] {
    let (dx, dy) = (side * rise.cos(), -rise.sin());
    // Along the leaf (f) and across it (w, in half widths).
    let at = |f: f32, w: f32| {
        (
            x + dx * length * f - dy * width * w,
            y + dy * length * f + dx * width * w,
        )
    };
    [
        at(0., 0.),
        at(0.32, 1.),
        at(0.72, 0.75),
        at(1., 0.),
        at(0.72, -0.75),
        at(0.32, -1.),
    ]
}

pub(super) fn leaf(
    path: &mut PathBuilder,
    foot: (f32, f32),
    side: f32,
    size: (f32, f32),
    rise: f32,
    p: &impl Fn(f32, f32) -> Point<Pixels>,
) {
    let corners = leaf_corners(foot, side, size, rise);
    polygon(path, &corners.map(|(x, y)| p(x, y)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether `(x, y)` is inside the polygon (even-odd rule).
    fn inside(polygon: &[(f32, f32)], (x, y): (f32, f32)) -> bool {
        let mut inside = false;
        for (i, &(x0, y0)) in polygon.iter().enumerate() {
            let (x1, y1) = polygon[(i + 1) % polygon.len()];
            if (y0 > y) != (y1 > y) && x < x0 + (y - y0) / (y1 - y0) * (x1 - x0) {
                inside = !inside;
            }
        }
        inside
    }

    /// How far `(x, y)` is from the polygon's edge.
    fn edge_distance(polygon: &[(f32, f32)], (x, y): (f32, f32)) -> f32 {
        let mut best = f32::MAX;
        for (i, &(x0, y0)) in polygon.iter().enumerate() {
            let (x1, y1) = polygon[(i + 1) % polygon.len()];
            let (dx, dy) = (x1 - x0, y1 - y0);
            let t = (((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
            best = best.min((x - (x0 + t * dx)).hypot(y - (y0 + t * dy)));
        }
        best
    }

    #[test]
    fn each_kind_has_its_own_silhouette_with_its_light_and_its_eye_inside_it() {
        let shapes = Kind::ALL.map(Kind::shape);
        assert!(shapes[0] != shapes[1] && shapes[1] != shapes[2] && shapes[0] != shapes[2]);
        for kind in Kind::ALL {
            let (shape, t) = (kind.shape(), tables(kind));
            let body = &t.petals[1];
            // A flower has the points or lobes of one: five at least.
            assert!(body.len() >= 12, "{kind:?}");
            // The lit copy and the eye stay inside the head, give or take a sixteenth of
            // the radius: a third of a pixel on a six pixel head.
            for corner in t.lit.iter().chain(&t.eye) {
                assert!(
                    inside(body, *corner) || edge_distance(body, *corner) < 1. / 16.,
                    "{kind:?}: {corner:?} leaves the silhouette"
                );
            }
            // The eye is the middle of the head, so the petals still read round it.
            let off = shape.eye_at.0.hypot(shape.eye_at.1);
            assert!(shape.eye + off < shape.outline.valley(), "{kind:?}");
            match shape.outline {
                Outline::Scallop { .. } => assert_eq!(t.lit.len(), 10, "{kind:?}"),
                Outline::Star { points, .. } => {
                    // The petals facing the light are a few of them, never none or all,
                    // and the run is on the light's own side.
                    let (first, lit) = lit_run(points).expect("some petals face the light");
                    assert!(
                        (1..=points / 2).contains(&lit),
                        "{kind:?}: {lit} of {points}"
                    );
                    assert_eq!(t.lit.len(), 2 * lit + 2, "{kind:?}");
                    let middle = first + lit / 2;
                    assert!(
                        faces_light(-FRAC_PI_2 + TAU * (middle % points) as f32 / points as f32),
                        "{kind:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_far_head_has_fewer_corners_than_a_near_one() {
        for kind in Kind::ALL {
            let outline = kind.shape().outline;
            assert!(outline.corners(false) <= outline.corners(true));
        }
        // A rose's lobes are the one outline that rounds off with distance.
        let rose = Kind::Rose.shape().outline;
        assert_eq!((rose.corners(false), rose.corners(true)), (10, 20));
    }

    #[test]
    fn a_stem_tapers_to_its_tip_and_follows_the_lean() {
        let [foot_l, mid_l, tip_l, tip_r, mid_r, foot_r] =
            stem_corners((50., 100.), 60., 8., (0., 0.), (1., 0.5));
        let (base_width, tip_width) = (foot_r.0 - foot_l.0, tip_r.0 - tip_l.0);
        assert!((base_width - 2.).abs() < 1e-4 && (tip_width - 1.).abs() < 1e-4);
        // The middle of the stem has bent by the lean's curve, the tip by the whole lean.
        let middle = (mid_l.0 + mid_r.0) / 2.;
        assert!(
            (middle - (50. + 8. * 0.45)).abs() < 1e-4,
            "bends with the lean"
        );
        assert!(
            tip_l.1 < mid_l.1 && mid_l.1 < foot_l.1,
            "the stem rises from foot to tip"
        );
        assert!(
            ((tip_l.0 + tip_r.0) / 2. - 58.).abs() < 1e-4,
            "the tip stands off by the lean"
        );
    }

    #[test]
    fn the_wind_bends_the_tip_most_and_leaves_the_foot_rooted() {
        let calm = stem_corners((50., 100.), 60., 8., (0., 0.), (1., 0.5));
        let blown = stem_corners((50., 100.), 60., 8., (10., 2.), (1., 0.5));
        // Left side: foot, middle, tip; the right side mirrors it.
        let moved = |i: usize| (blown[i].0 - calm[i].0, blown[i].1 - calm[i].1);
        assert_eq!(moved(0), (0., 0.), "the foot does not move");
        let (middle, tip) = (moved(1), moved(2));
        assert!(
            (middle.0 - 2.5).abs() < 1e-4 && (tip.0 - 10.).abs() < 1e-4,
            "a quarter at the middle, all at the tip"
        );
        assert!(tip.1 > 0., "and the tip sinks as it bends");
        assert_eq!(moved(3), tip);
        assert_eq!(moved(5), (0., 0.));
    }

    #[test]
    fn a_leaf_hangs_on_the_bent_stem_not_the_straight_one() {
        let (foot, bend) = ((50., 100.), (10., 2.));
        // The tip of the bent stem is where the whole bend and lean put it.
        assert_eq!(stem_point(foot, 60., 8., bend, 1.), (68., 62.));
        assert_eq!(stem_point(foot, 60., 8., bend, 0.), (50., 100.));
    }

    #[test]
    fn a_leaf_rises_from_the_stem_to_its_own_side() {
        for (side, rise) in [(1., 0.62), (-1., 0.85), (1., 0.5)] {
            let leaf = leaf_corners((10., 50.), side, (12., 3.), rise);
            let tip = leaf[3];
            assert_eq!(leaf[0], (10., 50.), "the foot is on the stem");
            assert!(tip.1 < 50., "a leaf rises, it does not droop");
            assert!(side * (tip.0 - 10.) > 0., "and goes out to its own side");
            assert!((((tip.0 - 10.).powi(2) + (tip.1 - 50.).powi(2)).sqrt() - 12.).abs() < 1e-3);
            // Widest a third of the way along, narrower again at the tip.
            let across =
                |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
            assert!((across(leaf[1], leaf[5]) - 6.).abs() < 1e-3);
            assert!(across(leaf[2], leaf[4]) < across(leaf[1], leaf[5]));
        }
    }

    #[test]
    fn the_lit_tone_is_lighter_and_the_deep_one_darker_in_the_same_hue() {
        for hue in [0., 0.14, 0.38, 0.75] {
            for l in [0.35, 0.5, 0.7, 0.85] {
                let base = Hsla {
                    h: hue,
                    s: 0.8,
                    l,
                    a: 1.,
                };
                let (lit, deep) = (lit_tone(base), deep_tone(base));
                assert!(lit.l > base.l && deep.l < base.l);
                assert!(lit.h == base.h && deep.h == base.h);
                assert!(deep.s < base.s, "shade is quieter, not louder");
            }
        }
    }
}
