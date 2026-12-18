//! The marks the Garden paints: trees, soil, shadows and plants, each batched into a few
//! paths so the paint-call count is a property of the code, not of the vault.
//!
//! The world and the Legend's pictures both stamp these pieces, so a picture in the key
//! is the mark itself, never a drawing of it that could drift.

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
    pub(super) fn add(
        &mut self,
        tree: &Tree,
        seed: u64,
        rem: f32,
        day: &Daylight,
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
        polygon(
            &mut self.trunks,
            &[
                p(x - trunk, y),
                p(x + trunk, y),
                p(x + trunk * 0.7, y - r),
                p(x - trunk * 0.7, y - r),
            ],
        );
        if !tree.pine {
            blob(&mut self.canopies, p, x, y - r * 1.7, r, r * 0.9, seed, 10);
            blob(
                &mut self.sunlit,
                p,
                x - r * 0.3,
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
        let pines = &mut self.pines;
        let sag = r * 0.12;
        pines.move_to(p(x, y - r * 2.6));
        for (k, (up, half)) in TIERS.iter().enumerate() {
            pines.line_to(p(x + r * half, y - r * up));
            if k < 2 {
                // In to the next tier's shoulder, along the skirt's sag.
                pines.curve_to(
                    p(x + r * half * 0.5, y - r * up),
                    p(x + r * half * 0.75, y - r * up + sag),
                );
            }
        }
        // A belly under the last tier, then up the left side the same way.
        let (foot, spread) = (y - r * TIERS[2].0, r * TIERS[2].1);
        pines.curve_to(p(x - spread, foot), p(x, foot + sag * 2.));
        for (up, half) in TIERS.iter().take(2).rev() {
            pines.line_to(p(x - r * half * 0.5, y - r * up));
            pines.curve_to(
                p(x - r * half, y - r * up),
                p(x - r * half * 0.75, y - r * up + sag),
            );
        }
        pines.close();
        // The lit half of each tier: the left, from the axis out. Below the top tier
        // it starts at the shoulder, where the tier above ends.
        let sunlit = &mut self.sunlit;
        let mut top = y - r * 2.6;
        for (k, (up, half)) in TIERS.iter().enumerate() {
            let base = y - r * up;
            let shoulder = if k == 0 { 0. } else { TIERS[k - 1].1 * 0.5 };
            sunlit.move_to(p(x - r * shoulder, top));
            sunlit.line_to(p(x - r * half, base));
            sunlit.line_to(p(x, base));
            if k > 0 {
                sunlit.line_to(p(x, top));
            }
            sunlit.close();
            top = base;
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
    /// shadow along the two front edges and a tuft of grass for each note.
    pub(super) fn add(
        &mut self,
        plot: &Plot,
        rem: f32,
        day: &Daylight,
        shadows: &mut Shadows,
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
                self.tufts
                    .line_to(p(x + side * rem * 1.5, y - rem * 0.35 * tall));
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
}

/// The plants of a frame, batched by quantized age (x dimmed), so the paint-call count
/// is a property of the code, not of the vault size. The selected plant is kept apart
/// and painted last, in the accent. Heads batch by kind and four steps of age (x
/// dimmed): at most 24 more calls, however many plants there are.
pub(super) struct Plants {
    stems: BTreeMap<usize, PathBuilder>,
    leaves: BTreeMap<usize, PathBuilder>,
    heads: BTreeMap<usize, PathBuilder>,
    selected_stem: PathBuilder,
    selected_leaves: PathBuilder,
}

impl Plants {
    /// Stems are plants, not UI lines, so they are a touch heavier than a hairline.
    fn stem_width() -> Pixels {
        px(scale::HAIRLINE_PX * 1.5)
    }

    pub(super) fn new() -> Self {
        Self {
            stems: BTreeMap::new(),
            leaves: BTreeMap::new(),
            heads: BTreeMap::new(),
            selected_stem: PathBuilder::stroke(Self::stem_width()),
            selected_leaves: PathBuilder::fill(),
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
        } = *stand;
        let stem = if selected {
            &mut self.selected_stem
        } else {
            self.stems
                .entry(bucket)
                .or_insert_with(|| PathBuilder::stroke(Self::stem_width()))
        };
        let height = base - top;
        let top_x = x + lean;

        stem.move_to(p(x, base));
        stem.curve_to(p(top_x, top), p(x + lean * 0.4, (base + top) * 0.5));

        // shortcut: drawn leaves cap at stem spacing so short stems stay readable,
        // upgrade when leaf count on tiny plants needs to stay exact.
        let leaf_count = in_refs
            .min(12)
            .min(((height / (rem * 0.5)) as usize).max(1));
        let leaf_path = if selected {
            &mut self.selected_leaves
        } else {
            self.leaves.entry(bucket).or_insert_with(PathBuilder::fill)
        };
        // A lily's leaves are long and slim, a sunflower's broad.
        let (long, broad) = kind.leaf();
        for leaf in 0..leaf_count {
            let t = (leaf + 1) as f32 / (leaf_count + 1) as f32;
            // Follow the stem's curve so leaves sit on it, not beside it.
            let attach_x = x + lean * (0.8 * t * (1. - t) + t * t);
            let attach_y = base - height * t;
            // Flat diamonds along the plot axes, alternating sides up the stem.
            let (axis_x, axis_y) = if leaf % 2 == 0 { (1., 0.5) } else { (-1., 0.5) };
            // Leaves alternate sides, so one may reach past the next attachment.
            let spacing = height / (leaf_count + 1) as f32;
            let length = (spacing * 1.6).clamp(rem * 0.3, rem * 0.8)
                * (0.85 + jitter(seed, leaf as u32 + 9) * 0.2)
                * long;
            let width = (length * 0.3).clamp(rem * 0.08, rem * 0.2) * broad;
            let (mid_x, mid_y) = (
                attach_x + axis_x * length * 0.5,
                attach_y + axis_y * length * 0.5,
            );
            polygon(
                leaf_path,
                &[
                    p(attach_x, attach_y),
                    p(mid_x - axis_y * width, mid_y + axis_x * width),
                    p(attach_x + axis_x * length, attach_y + axis_y * length),
                    p(mid_x + axis_y * width, mid_y - axis_x * width),
                ],
            );
        }
        // The head sits on the stem's tip: a bud, which three references open to half
        // as big again. The selected plant's is part of it, in the accent.
        let radius =
            (height * 0.12).clamp(rem * 0.26, rem * 0.36) * if in_refs >= 3 { 1.5 } else { 1. };
        let head = if selected {
            &mut self.selected_leaves
        } else {
            self.heads
                .entry(head_key(kind, bucket))
                .or_insert_with(PathBuilder::fill)
        };
        paint_head(head, kind, (top_x, top - radius * 0.55), radius, p);
    }

    pub(super) fn paint(self, colors: PlantColors, selected: bool, window: &mut Window) {
        for (bucket, path) in self.stems {
            if let Ok(path) = path.build() {
                window.paint_path(path, bucket_color(bucket, colors));
            }
        }
        for (bucket, path) in self.leaves {
            if let Ok(path) = path.build() {
                window.paint_path(path, bucket_color(bucket, colors));
            }
        }
        for (key, path) in self.heads {
            if let Ok(path) = path.build() {
                window.paint_path(path, head_color(key, colors));
            }
        }
        if selected {
            if let Ok(path) = self.selected_stem.build() {
                window.paint_path(path, colors.accent);
            }
            if let Ok(path) = self.selected_leaves.build() {
                window.paint_path(path, colors.accent);
            }
        }
    }
}
