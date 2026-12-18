//! The marks the Garden paints: trees, soil, shadows and plants, each batched into a few
//! paths so the paint-call count is a property of the code, not of the vault.
//!
//! The world and the Legend's pictures both stamp these pieces, so a picture in the key
//! is the mark itself, never a drawing of it that could drift.

use super::flowers::{self, HeadPaths, lit_leaf_tone, paint_head};
use super::wind;
use super::*;

/// A slightly lumpy ellipse of `n` corners, at most 10: a canopy is not compass-drawn.
/// An array and `polygon`, not a Vec and `add_polygon`: daylight paints up to four blobs
/// per plant per frame, and a plant's pool is a few pixels across, so it gets fewer
/// corners than a canopy.
#[allow(clippy::too_many_arguments)]
pub(super) fn blob(
    path: &mut PathBuilder,
    p: &impl Fn(f32, f32) -> Point<Pixels>,
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    seed: u64,
    n: usize,
) {
    let mut ring = [point(px(0.), px(0.)); 10];
    for (k, corner) in ring.iter_mut().enumerate().take(n) {
        let angle = k as f32 * std::f32::consts::TAU / n as f32;
        let lump = 0.9 + jitter(seed, 40 + k as u32) * 0.2;
        *corner = p(x + rx * lump * angle.cos(), y + ry * lump * angle.sin());
    }
    polygon(path, &ring[..n]);
}

/// Shadows on the ground: beds and plants share two paths, a faint wide halo under a
/// firmer core.
pub(super) struct Shadows {
    halo: PathBuilder,
    core: PathBuilder,
}

impl Shadows {
    pub(super) fn new() -> Self {
        Self {
            halo: PathBuilder::fill(),
            core: PathBuilder::fill(),
        }
    }

    /// A taller plant throws a longer shadow, as a small pool at its foot.
    pub(super) fn plant(
        &mut self,
        stand: &Stand,
        rem: f32,
        day: &Daylight,
        p: &impl Fn(f32, f32) -> Point<Pixels>,
    ) {
        if !day.is_on() {
            return;
        }
        let (sx, sy) = day.shadow_offset((stand.base - stand.top) * 0.8);
        let (x, foot) = (stand.x + sx, stand.base + sy);
        blob(
            &mut self.halo,
            p,
            x,
            foot,
            rem * 0.5,
            rem * 0.2,
            stand.seed,
            8,
        );
        blob(
            &mut self.core,
            p,
            x,
            foot,
            rem * 0.3,
            rem * 0.11,
            stand.seed,
            6,
        );
    }

    pub(super) fn paint(self, colors: PlantColors, window: &mut Window) {
        if !colors.day.is_on() {
            return;
        }
        let core = colors.shadow();
        for (path, color) in [(self.halo, core.opacity(0.5)), (self.core, core)] {
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }
}

/// The wood between the beds: shadows, trunks, canopies and pines, with the sunlit part
/// of each in one more batch.
pub(super) struct Wood {
    halos: PathBuilder,
    shadows: PathBuilder,
    trunks: PathBuilder,
    canopies: PathBuilder,
    pines: PathBuilder,
    sunlit: PathBuilder,
}

impl Wood {
    pub(super) fn new() -> Self {
        Self {
            halos: PathBuilder::fill(),
            shadows: PathBuilder::fill(),
            trunks: PathBuilder::fill(),
            canopies: PathBuilder::fill(),
            pines: PathBuilder::fill(),
            sunlit: PathBuilder::fill(),
        }
    }

    /// One tree. The index, not the visible count, seeds the lumps: a tree keeps its shape.
    /// `lean` is the wind's push on it, a signed share of a full bend (+1 to the right): a
    /// canopy moves a fifth of its radius at most, and the higher a pine's tier the more.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn add(
        &mut self,
        tree: &Tree,
        seed: u64,
        rem: f32,
        day: &Daylight,
        lean: f32,
        p: &impl Fn(f32, f32) -> Point<Pixels>,
    ) {
        let (x, y, r) = (tree.x, tree.y, tree.r);
        let (sx, sy) = day.shadow_offset(r * 2.);
        blob(
            &mut self.shadows,
            p,
            x + r * 0.2 + sx,
            y + sy,
            r * 0.9,
            r * 0.32,
            seed,
            10,
        );
        if day.is_on() {
            blob(
                &mut self.halos,
                p,
                x + r * 0.2 + sx,
                y + sy,
                r * 1.25,
                r * 0.5,
                seed,
                10,
            );
        }
        let trunk = rem * 0.07;
        // The trunk bends a little under its canopy, so the two stay joined.
        let head = lean * r * 0.08;
        polygon(
            &mut self.trunks,
            &[
                p(x - trunk, y),
                p(x + trunk, y),
                p(x + trunk * 0.7 + head, y - r),
                p(x - trunk * 0.7 + head, y - r),
            ],
        );
        if !tree.pine {
            let swing = lean * r * 0.2;
            blob(
                &mut self.canopies,
                p,
                x + swing,
                y - r * 1.7,
                r,
                r * 0.9,
                seed,
                10,
            );
            blob(
                &mut self.sunlit,
                p,
                x - r * 0.3 + swing,
                y - r * 2.0,
                r * 0.45,
                r * 0.35,
                seed ^ 1,
                10,
            );
            return;
        }
        // A toy pine: three chubby tiers in one outline (so the tiers never double
        // the fill) whose skirts sag a little, with the round tree's patch of
        // light as a lit left half. Each tier is `(height of its base, half width)`.
        const TIERS: [(f32, f32); 3] = [(1.85, 0.55), (1.15, 0.85), (0.45, 1.1)];
        let sag = r * 0.12;
        // A point `dx` off the axis at `up` radii high and `down` lower, moved by the wind
        // as far as its height: the tip sways most, the skirt hardly.
        let at = |dx: f32, up: f32, down: f32| {
            let reach = up / 2.6;
            p(x + dx + lean * r * 0.28 * reach * reach, y - r * up + down)
        };
        let pines = &mut self.pines;
        pines.move_to(at(0., 2.6, 0.));
        for (k, (up, half)) in TIERS.iter().enumerate() {
            pines.line_to(at(r * half, *up, 0.));
            if k < 2 {
                // In to the next tier's shoulder, along the skirt's sag.
                pines.curve_to(at(r * half * 0.5, *up, 0.), at(r * half * 0.75, *up, sag));
            }
        }
        // A belly under the last tier, then up the left side the same way.
        let (foot, spread) = (TIERS[2].0, r * TIERS[2].1);
        pines.curve_to(at(-spread, foot, 0.), at(0., foot, sag * 2.));
        for (up, half) in TIERS.iter().take(2).rev() {
            pines.line_to(at(-r * half * 0.5, *up, 0.));
            pines.curve_to(at(-r * half, *up, 0.), at(-r * half * 0.75, *up, sag));
        }
        pines.close();
        // The lit half of each tier: the left, from the axis out. Below the top tier
        // it starts at the shoulder, where the tier above ends.
        let sunlit = &mut self.sunlit;
        let mut top = 2.6;
        for (k, (up, half)) in TIERS.iter().enumerate() {
            let shoulder = if k == 0 { 0. } else { TIERS[k - 1].1 * 0.5 };
            sunlit.move_to(at(-r * shoulder, top, 0.));
            sunlit.line_to(at(-r * half, *up, 0.));
            sunlit.line_to(at(0., *up, 0.));
            if k > 0 {
                sunlit.line_to(at(0., top, 0.));
            }
            sunlit.close();
            top = *up;
        }
    }

    pub(super) fn paint(self, colors: PlantColors, window: &mut Window) {
        let shadow = colors.shadow();
        let tree_shadow = if colors.day.is_on() {
            shadow
        } else {
            colors.border.opacity(0.35)
        };
        for (path, color) in [
            (self.halos, shadow.opacity(0.5)),
            (self.shadows, tree_shadow),
            (self.trunks, colors.border),
            (self.canopies, colors.green.opacity(0.4)),
            (self.pines, colors.green.opacity(0.5)),
            (self.sunlit, colors.green.opacity(0.35)),
        ] {
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }
}

/// The soil: three flat steps of the border token for each slab, no tile edges (the
/// outline alone reads cleaner at 1,000 notes), and the grass that grows on them.
pub(super) struct Soil {
    tops: PathBuilder,
    left_faces: PathBuilder,
    right_faces: PathBuilder,
    outlines: PathBuilder,
    /// What grows on the soil, batched across every plot: it thickens with the bed.
    tufts: PathBuilder,
}

impl Soil {
    pub(super) fn new() -> Self {
        Self {
            tops: PathBuilder::fill(),
            left_faces: PathBuilder::fill(),
            right_faces: PathBuilder::fill(),
            outlines: PathBuilder::stroke(px(scale::HAIRLINE_PX)),
            tufts: PathBuilder::stroke(px(scale::HAIRLINE_PX)),
        }
    }

    /// One bed: its slab with the pushed corners and skirt, its outline, a strip of
    /// shadow along the two front edges and a tuft of grass for each note, leaning with
    /// the wind (`lean`, a signed share of a full bend).
    pub(super) fn add(
        &mut self,
        plot: &Plot,
        rem: f32,
        day: &Daylight,
        shadows: &mut Shadows,
        lean: f32,
        p: &impl Fn(f32, f32) -> Point<Pixels>,
    ) {
        let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
        let skirt = rem * scale::X2;
        let corners = plot.corners(dx, dy);
        let [top, right, bottom, left] = corners;
        polygon(&mut self.tops, &corners.map(|(x, y)| p(x, y)));
        polygon(
            &mut self.left_faces,
            &[
                p(left.0, left.1),
                p(bottom.0, bottom.1),
                p(bottom.0, bottom.1 + skirt),
                p(left.0, left.1 + skirt),
            ],
        );
        polygon(
            &mut self.right_faces,
            &[
                p(bottom.0, bottom.1),
                p(right.0, right.1),
                p(right.0, right.1 + skirt),
                p(bottom.0, bottom.1 + skirt),
            ],
        );
        if day.is_on() {
            // A strip along the slab's two front edges, so it never lies under the
            // slab's see-through faces. It leans away from the sun.
            let (sx, sy) = day.shadow_offset(rem * 2.);
            for (reach, path) in [(1.8, &mut shadows.halo), (1., &mut shadows.core)] {
                let (ox, oy) = (sx * reach, sy * reach + rem * 0.2 * reach);
                polygon(
                    path,
                    &[
                        p(left.0, left.1 + skirt),
                        p(bottom.0, bottom.1 + skirt),
                        p(right.0, right.1 + skirt),
                        p(right.0 + ox, right.1 + skirt + oy),
                        p(bottom.0 + ox, bottom.1 + skirt + oy),
                        p(left.0 + ox, left.1 + skirt + oy),
                    ],
                );
            }
        }
        self.outlines.move_to(p(top.0, top.1));
        for corner in [right, bottom, left, top] {
            self.outlines.line_to(p(corner.0, corner.1));
        }

        let (cols, rows) = (plot.cols as f32, plot.rows as f32);
        let lane = |n: u32| jitter(plot.seed, 100 + n);
        // Grass: one tuft per note, so a bed's turf is as full as the folder.
        for i in 0..plot.count as u32 {
            let (x, y) = plot.at(lane(i * 2) * cols, lane(i * 2 + 1) * rows, dx, dy);
            for (side, tall) in [(-0.12, 0.6), (0., 1.), (0.12, 0.7)] {
                self.tufts.move_to(p(x + side * rem, y));
                self.tufts.line_to(p(
                    x + side * rem * 1.5 + lean * rem * 0.18 * tall,
                    y - rem * 0.35 * tall,
                ));
            }
        }
    }

    pub(super) fn paint(self, colors: PlantColors, window: &mut Window) {
        for (path, color) in [
            (self.tops, colors.border.opacity(0.25)),
            (self.right_faces, colors.border.opacity(0.45)),
            (self.left_faces, colors.border.opacity(0.65)),
        ] {
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
        if let Ok(path) = self.outlines.build() {
            window.paint_path(path, colors.border);
        }
        if let Ok(path) = self.tufts.build() {
            window.paint_path(path, colors.green.opacity(0.55));
        }
    }
}

/// A plant as the painter needs it: where it stands and what it says.
pub(super) struct Stand {
    /// Where the stem meets the ground.
    pub(super) x: f32,
    pub(super) base: f32,
    /// The stem's tip, where the head sits.
    pub(super) top: f32,
    /// How far the tip stands off the foot, sideways: each plant's own, from its hash.
    pub(super) lean: f32,
    pub(super) seed: u64,
    pub(super) kind: Kind,
    pub(super) in_refs: usize,
    /// The plant's age bucket times two, plus one when something else is pointed at.
    pub(super) bucket: usize,
    /// The pointed-at plant is drawn apart, in the accent.
    pub(super) selected: bool,
    /// The wind's push on it, a signed share of a full bend (+1 to the right).
    pub(super) sway: f32,
}

/// What grows green on a plant, in two batches: stems and the leaves in the shade (one
/// colour), and the leaves that stand on the lit side.
struct Foliage {
    green: PathBuilder,
    lit: PathBuilder,
}

impl Foliage {
    fn new() -> Self {
        Self {
            green: PathBuilder::fill(),
            lit: PathBuilder::fill(),
        }
    }

    fn paint(self, color: Hsla, window: &mut Window) {
        for (path, color) in [(self.green, color), (self.lit, lit_leaf_tone(color))] {
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }
}

/// The plants of a frame, batched by quantized age (x dimmed), so the paint-call count
/// is a property of the code, not of the vault size: at most 16 foliage batches of
/// two, and 24 heads (three kinds by four steps of age, dimmed or not) of three, plus
/// the selected plant's five. The selected plant is kept apart and painted last, in the
/// accent.
pub(super) struct Plants {
    foliage: BTreeMap<usize, Foliage>,
    heads: BTreeMap<usize, HeadPaths>,
    selected: Foliage,
    selected_head: HeadPaths,
}

/// A stem's half width at its foot and at its tip, in rem: it scales with the world,
/// and a tree's trunk (0.07) is thicker than any stem.
const STEM: (f32, f32) = (0.055, 0.032);

impl Plants {
    pub(super) fn new() -> Self {
        Self {
            foliage: BTreeMap::new(),
            heads: BTreeMap::new(),
            selected: Foliage::new(),
            selected_head: HeadPaths::new(),
        }
    }

    /// One plant: its stem, a leaf for each note that links to it, and its head.
    pub(super) fn add(&mut self, stand: &Stand, rem: f32, p: &impl Fn(f32, f32) -> Point<Pixels>) {
        let Stand {
            x,
            base,
            top,
            lean,
            seed,
            kind,
            in_refs,
            bucket,
            selected,
            sway,
        } = *stand;
        let foliage = if selected {
            &mut self.selected
        } else {
            self.foliage.entry(bucket).or_insert_with(Foliage::new)
        };
        let height = base - top;
        // The wind bends the tip sideways, and the tip sinks as the stem arcs.
        let push = sway * height * wind::BEND;
        let bend = (push, push * push / (2. * height.max(1.)));
        flowers::stem(
            &mut foliage.green,
            (x, base),
            top,
            lean,
            bend,
            (rem * STEM.0, rem * STEM.1),
            p,
        );

        // shortcut: drawn leaves cap at stem spacing so short stems stay readable,
        // upgrade when leaf count on tiny plants needs to stay exact.
        let leaf_count = in_refs
            .min(12)
            .min(((height / (rem * 0.5)) as usize).max(1));
        // A lily's leaves are long and slim, a sunflower's broad.
        let (long, broad, rise) = kind.leaf();
        for leaf in 0..leaf_count {
            let t = (leaf + 1) as f32 / (leaf_count + 1) as f32;
            // Follow the stem's curve so leaves sit on it, not beside it.
            let attach = (x + lean * (0.8 * t * (1. - t) + t * t), base - height * t);
            // Alternating sides up the stem; the left ones catch the light.
            let side = if leaf % 2 == 0 { 1. } else { -1. };
            // Leaves alternate sides, so one may reach past the next attachment.
            let spacing = height / (leaf_count + 1) as f32;
            let length = (spacing * 1.6).clamp(rem * 0.3, rem * 0.8)
                * (0.85 + jitter(seed, leaf as u32 + 9) * 0.2)
                * long;
            let width = (length * 0.22).clamp(rem * 0.07, rem * 0.14) * broad;
            let path = if side < 0. {
                &mut foliage.lit
            } else {
                &mut foliage.green
            };
            flowers::leaf(path, attach, side, (length, width), rise, p);
        }
        // The head sits on the stem's tip: a bud, which three references open to half
        // as big again. The selected plant's is part of it, in the accent.
        let radius =
            (height * 0.14).clamp(rem * 0.36, rem * 0.46) * if in_refs >= 3 { 1.45 } else { 1. };
        let head = if selected {
            &mut self.selected_head
        } else {
            self.heads
                .entry(head_key(kind, bucket))
                .or_insert_with(HeadPaths::new)
        };
        paint_head(
            head,
            kind,
            (x + lean + bend.0, top + bend.1 - radius * 0.55),
            radius,
            p,
        );
    }

    pub(super) fn paint(self, colors: PlantColors, selected: bool, window: &mut Window) {
        for (bucket, foliage) in self.foliage {
            foliage.paint(bucket_color(bucket, colors), window);
        }
        for (key, head) in self.heads {
            for (path, color) in head.tones(head_color(key, colors)) {
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        }
        if selected {
            self.selected.paint(colors.accent, window);
            for (path, color) in self.selected_head.tones(colors.accent) {
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        }
    }

    /// How many paths a frame of these plants paints, for the bound the tests pin.
    #[cfg(test)]
    pub(super) fn batches(&self) -> usize {
        2 * self.foliage.len() + 3 * self.heads.len() + 5
    }
}
