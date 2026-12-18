//! The Garden: notes as plants on folder beds, references as leaves and roots.

use super::*;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::time::UNIX_EPOCH;

use super::daylight::{Daylight, Role, local_minutes};
use super::panes::pane_index;
use app_runtime::garden::Cell;
use gpui_kit::{
    Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PinchEvent,
    Point, canvas,
};
#[cfg(test)]
pub(super) use legend::Specimen;
use marks::{Plants, Shadows, Soil, Stand, Wood};
use wind::Wind;

mod flowers;
mod legend;
mod marks;
mod wind;

/// A loaded garden, ordered bed by bed so a plant index is also its display order.
#[derive(Clone)]
pub(super) struct Garden {
    pub plants: Vec<Plant>,
    beds: Vec<Bed>,
    adjacency: Vec<Vec<usize>>,
    /// Where the user put each bed (folder to top-corner cell); a folder with no
    /// entry is placed by the layout.
    positions: BTreeMap<String, Cell>,
}

#[derive(Clone)]
pub(super) struct Plant {
    pub path: String,
    pub title: String,
    pub name: String,
    pub in_refs: usize,
    pub size: u64,
    pub mtime_ns: i64,
    created: Option<String>,
    seed: u64,
    kind: Kind,
}

/// What a note grows into. The kind is a fact about the name, not the note: it comes
/// from the file name alone, so a note keeps its kind when it moves to another folder
/// and grows something else when it is renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Rose,
    Lily,
    Sunflower,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Rose, Self::Lily, Self::Sunflower];

    /// A hash of the file stem, so neighbours differ and the extension never matters.
    fn of(name: &str) -> Self {
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        Self::ALL[(name_seed(stem) % Self::ALL.len() as u64) as usize]
    }

    /// Leaf length and width against a plain leaf, and how steeply it rises from the
    /// stem in radians: a lily's are long, slim and steep, a sunflower's broad and low.
    fn leaf(self) -> (f32, f32, f32) {
        match self {
            Self::Rose => (1., 1., 0.62),
            Self::Lily => (1.5, 0.6, 0.85),
            Self::Sunflower => (1.05, 1.5, 0.5),
        }
    }
}

#[derive(Clone)]
struct Bed {
    folder: String,
    start: usize,
    len: usize,
    /// From the folder name, so a bed keeps its shape as it fills.
    seed: u64,
}

fn name_seed(name: &str) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&blake3::hash(name.as_bytes()).as_bytes()[..8]);
    u64::from_le_bytes(bytes)
}

#[derive(Clone)]
pub(super) enum GardenLoad {
    Loading,
    Loaded(Rc<Garden>),
    Error(String),
}

pub(super) struct GardenView {
    pub state: GardenLoad,
    pub hover: Option<usize>,
    pub focus: Option<usize>,
    layout: Rc<RefCell<Layout>>,
    bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    /// Where the world's origin sits in the pane; `None` keeps it centred.
    pan: Option<(f32, f32)>,
    /// Where the pan is easing to; every input moves this, never the pan, so a
    /// slow frame still lands the world in the same place.
    target: Option<(f32, f32)>,
    /// Whether a frame loop is already chasing `target`.
    following: bool,
    drag: Option<Drag>,
    /// Arrange mode: the grid shows and a press on a bed picks it up.
    pub arranging: bool,
    bed_drag: Option<BedDrag>,
    pub legend_hidden: bool,
    /// Keeps the frames coming while the wind moves the world.
    wind_loop: motion::Ambient,
    /// How much the world is scaled; the Garden's own, not the window zoom.
    /// shortcut: not saved between sessions, upgrade if people want it kept.
    pub zoom: f32,
    /// The [`VaultEpoch`] this state was asked for: while it is still the app's, a visit
    /// or a new window reads nothing again. `None` before the first load and after a
    /// failed one.
    epoch: Option<u64>,
}

/// Counts the changes that could alter what the Garden shows: a save, a rename, a move, a
/// delete, a new note, a change on disk. One per app, so a save in any window is seen by
/// every other window's Garden.
#[derive(Default)]
struct VaultEpoch(u64);

impl Global for VaultEpoch {}

const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 2.5;
/// One press of `+` or `-`.
const ZOOM_STEP: f32 = 1.25;

/// The pan that keeps the world point under `anchor` still while the world
/// scales by `factor`.
fn zoom_pan(pan: (f32, f32), anchor: (f32, f32), factor: f32) -> (f32, f32) {
    (
        anchor.0 - (anchor.0 - pan.0) * factor,
        anchor.1 - (anchor.1 - pan.1) * factor,
    )
}

/// A press on the world: it pans once it moves, and opens a plant if it never does.
struct Drag {
    from: Point<Pixels>,
    pan: (f32, f32),
    moved: bool,
}

/// A bed held in arrange mode. It snaps from cell to cell and only ever rests on
/// a free one; a cell it cannot have is shown, not entered.
struct BedDrag {
    bed: usize,
    /// Where the pointer took hold, in tiles from the bed's top corner.
    grab: (f32, f32),
    /// Every bed's cell when it was picked up, for Escape.
    before: BTreeMap<String, Cell>,
    /// The cell under the pointer when the bed cannot go there.
    blocked: Option<Cell>,
    moved: bool,
}

impl Default for GardenView {
    fn default() -> Self {
        Self {
            state: GardenLoad::Loading,
            hover: None,
            focus: None,
            layout: Rc::new(RefCell::new(Layout::default())),
            bounds: Rc::new(RefCell::new(None)),
            pan: None,
            target: None,
            following: false,
            drag: None,
            arranging: false,
            bed_drag: None,
            legend_hidden: true,
            wind_loop: motion::Ambient::default(),
            zoom: 1.,
            epoch: None,
        }
    }
}

/// Keep the world on screen: a world narrower than the pane is centred on that
/// axis. A wider one may be dragged until its edge reaches the pane's middle, so
/// every bed can be brought clear of the pane edge, but never out of sight.
fn clamp_pan(pan: Option<(f32, f32)>, world: (f32, f32), view: (f32, f32)) -> (f32, f32) {
    let axis = |pan: Option<f32>, world: f32, view: f32| {
        let centred = (view - world) / 2.;
        if world <= view {
            centred
        } else {
            pan.unwrap_or(centred).clamp(view / 2. - world, view / 2.)
        }
    };
    (
        axis(pan.map(|pan| pan.0), world.0, view.0),
        axis(pan.map(|pan| pan.1), world.1, view.1),
    )
}

/// One frame of easing `pan` toward `target` by `share` of the gap; within a
/// quarter pixel it lands exactly, so the frame loop ends.
fn follow_step(pan: (f32, f32), target: (f32, f32), share: f32) -> ((f32, f32), bool) {
    let next = (
        pan.0 + (target.0 - pan.0) * share,
        pan.1 + (target.1 - pan.1) * share,
    );
    if (target.0 - next.0).abs() < 0.25 && (target.1 - next.1).abs() < 0.25 {
        (target, true)
    } else {
        (next, false)
    }
}

impl Garden {
    /// Build the model from index rows and resolved link edges.
    pub(super) fn build(
        notes: Vec<app_core::index::NoteSummary>,
        edges: Vec<app_core::index::LinkEdge>,
    ) -> Self {
        let paths: BTreeSet<&str> = notes.iter().map(|note| note.path.as_str()).collect();
        // One edge per source/target pair, so a repeated link is one reference.
        let mut pairs = BTreeSet::new();
        for edge in &edges {
            let Some(target) = edge
                .target
                .as_deref()
                .filter(|target| paths.contains(target))
            else {
                continue;
            };
            if paths.contains(edge.source.as_str()) && edge.source != target {
                pairs.insert((edge.source.clone(), target.to_owned()));
            }
        }
        let mut in_refs: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, target) in &pairs {
            *in_refs.entry(target.as_str()).or_default() += 1;
        }

        let mut folders: BTreeMap<String, Vec<Plant>> = BTreeMap::new();
        for note in notes {
            let folder = note
                .path
                .rsplit_once('/')
                .map_or_else(String::new, |(folder, _)| folder.to_owned());
            let name = note
                .path
                .rsplit_once('/')
                .map_or(note.path.as_str(), |(_, name)| name)
                .to_owned();
            folders.entry(folder).or_default().push(Plant {
                in_refs: in_refs.get(note.path.as_str()).copied().unwrap_or(0),
                seed: name_seed(&note.path),
                kind: Kind::of(&name),
                path: note.path,
                title: note.title,
                name,
                size: note.size,
                mtime_ns: note.mtime_ns,
                created: note.created,
            });
        }

        let mut plants = Vec::new();
        let mut beds = Vec::new();
        for (folder, mut bed) in folders {
            bed.sort_by(plant_order);
            let start = plants.len();
            let len = bed.len();
            plants.extend(bed);
            let seed = name_seed(&folder);
            beds.push(Bed {
                folder,
                start,
                len,
                seed,
            });
        }

        // Resolve edges to display order, not the index's note order.
        let position: BTreeMap<&str, usize> = plants
            .iter()
            .enumerate()
            .map(|(index, plant)| (plant.path.as_str(), index))
            .collect();
        let mut adjacency = vec![Vec::new(); plants.len()];
        for (source, target) in pairs {
            let (Some(&source), Some(&target)) =
                (position.get(source.as_str()), position.get(target.as_str()))
            else {
                continue;
            };
            adjacency[source].push(target);
            adjacency[target].push(source);
        }

        Self {
            plants,
            beds,
            adjacency,
            positions: BTreeMap::new(),
        }
    }
}

fn plant_order(a: &Plant, b: &Plant) -> std::cmp::Ordering {
    // shortcut: `created` sorts as an ISO string; upgrade when frontmatter mixes
    // offsets or human date formats.
    match (&a.created, &b.created) {
        (Some(a_date), Some(b_date)) => a_date
            .cmp(b_date)
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.path.cmp(&b.path)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.name.cmp(&b.name).then_with(|| a.path.cmp(&b.path)),
    }
}

/// `[x0, y0, x1, y1]` in world pixels.
type Rect = [f32; 4];

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[derive(Default)]
struct Layout {
    /// One per plant, in plant order, so `spots[index]` is that plant's spot.
    spots: Vec<Spot>,
    plots: Vec<Plot>,
    /// Positions into `spots`, back rows first so front plants paint over back ones.
    paint_order: Vec<usize>,
    labels: Vec<BedLabel>,
    /// The wood between the beds, back to front.
    trees: Vec<Tree>,
    /// The world's size; the pane pans over it.
    width: f32,
    height: f32,
    /// What the world was moved by so its first bed clears the padding. Frozen
    /// while a bed is dragged, so the world does not slide under the pointer.
    shift: (f32, f32),
    /// The rem size this was computed for; `None` after a reload, so a pan or a
    /// hover never redoes the placement.
    rem: Option<u32>,
    /// Each bed's cell and the saved cells it was placed against. Every length here grows
    /// with the rem, so the same cells stand at any zoom and only the pixels change.
    cells: Vec<Cell>,
    placed_against: BTreeMap<String, Cell>,
}

/// A bed's name and note count, centred under its front corner.
struct BedLabel {
    name: String,
    count: usize,
    x: f32,
    y: f32,
    width: f32,
}

struct Tree {
    /// Where the trunk meets the ground.
    x: f32,
    y: f32,
    r: f32,
    pine: bool,
}

struct Spot {
    index: usize,
    /// Where the plant stands: its cell, nudged by its own hash so no row is ruled.
    x: f32,
    top: f32,
    base: f32,
    /// The cell's centre, so arrow keys walk the grid, not the nudges.
    cx: f32,
    cy: f32,
    col: usize,
    row: usize,
    plot: usize,
}

/// One folder bed as a rhombus slab: `top_x/top_y` is its top corner, and the
/// other corners follow from `cols`/`rows` at the ISO pitch.
struct Plot {
    top_x: f32,
    top_y: f32,
    /// The top corner's tile cell: `u` along the columns, `v` along the rows.
    cell: Cell,
    cols: usize,
    rows: usize,
    /// Plants on this plot, which sets how much grows around them.
    count: usize,
    seed: u64,
}

impl Plot {
    /// A point on the slab in plot coordinates (`u` along columns, `v` along rows).
    fn at(&self, u: f32, v: f32, dx: f32, dy: f32) -> (f32, f32) {
        (self.top_x + (u - v) * dx, self.top_y + (u + v) * dy)
    }

    /// A world point in plot coordinates, the inverse of `at`.
    fn uv(&self, x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
        let (a, b) = ((x - self.top_x) / dx, (y - self.top_y) / dy);
        ((a + b) / 2., (b - a) / 2.)
    }

    /// Whether a world point lies on the slab, grown by `margin` tiles each way.
    fn covers(&self, x: f32, y: f32, dx: f32, dy: f32, margin: f32) -> bool {
        let (u, v) = self.uv(x, y, dx, dy);
        (-margin..=self.cols as f32 + margin).contains(&u)
            && (-margin..=self.rows as f32 + margin).contains(&v)
    }

    /// The four corners of one plant cell, so the hover marker sits on the slab.
    fn cell_corners(&self, col: usize, row: usize, dx: f32, dy: f32) -> [(f32, f32); 4] {
        let [top, right, bottom, left] = self.corners(dx, dy);
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        let at = |u: f32, v: f32| {
            let (s, t) = (u / cols, v / rows);
            (
                (1. - s) * (1. - t) * top.0
                    + s * (1. - t) * right.0
                    + s * t * bottom.0
                    + (1. - s) * t * left.0,
                (1. - s) * (1. - t) * top.1
                    + s * (1. - t) * right.1
                    + s * t * bottom.1
                    + (1. - s) * t * left.1,
            )
        };
        let (u, v) = (col as f32, row as f32);
        [at(u, v), at(u + 1., v), at(u + 1., v + 1.), at(u, v + 1.)]
    }

    /// Top, right, bottom, left: the slab is a ruled rhombus whose corners stand on
    /// grid lines, so a bed, its cells and the arrange grid always agree.
    fn corners(&self, dx: f32, dy: f32) -> [(f32, f32); 4] {
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        [
            self.at(0., 0., dx, dy),
            self.at(cols, 0., dx, dy),
            self.at(cols, rows, dx, dy),
            self.at(0., rows, dx, dy),
        ]
    }
}

/// A bed's slab as columns by rows: squarish, so a folder reads as a plot.
fn bed_size(len: usize) -> (usize, usize) {
    let cols = ((len as f32).sqrt().ceil() as usize).max(1);
    (cols, len.div_ceil(cols).max(1))
}

/// A bed's top corner in world pixels, before the world's shift.
fn cell_top(cell: Cell, dx: f32, dy: f32) -> (f32, f32) {
    ((cell.0 - cell.1) as f32 * dx, (cell.0 + cell.1) as f32 * dy)
}

/// The cells of one band of distance from the origin, nearest first. Distance is
/// on screen, with sideways counting twice: a bed's room is wider than it is
/// tall, so beds gather round a point and stack down the pane before they run
/// along it. Each cell is visited once over all bands.
fn band(band: i32) -> Vec<Cell> {
    const WIDTH: i32 = 64;
    let (lo, hi) = (band * WIDTH, (band + 1) * WIDTH);
    let reach = (hi as f32).sqrt().ceil() as i32;
    let mut cells = Vec::new();
    // `side` is u - v and `down` is u + v, which always share a parity.
    for side in -reach / 2 - 1..=reach / 2 + 1 {
        for down in -reach..=reach {
            let key = (2 * side).pow(2) + down.pow(2);
            if (side + down) % 2 == 0 && (lo..hi).contains(&key) {
                cells.push((key, ((down + side) / 2, (down - side) / 2)));
            }
        }
    }
    cells.sort();
    cells.into_iter().map(|(_, cell)| cell).collect()
}

/// The cells a bed holds: its slab and a one-tile margin on the front sides, so two
/// beds that share no cell are at least a tile apart.
fn claim(cell: Cell, (cols, rows): (usize, usize)) -> [i32; 4] {
    [
        cell.0,
        cell.1,
        cell.0 + cols as i32 + 1,
        cell.1 + rows as i32 + 1,
    ]
}

fn clear(a: &[i32; 4], b: &[i32; 4]) -> bool {
    a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]
}

/// Every bed's cell. A bed the user placed keeps its cell unless another bed's cells are
/// in the way (it grew, or the file was edited by hand). Only cells decide for a placed
/// bed, so beds can be packed tight by hand; a bed with no saved cell also keeps its
/// `reach` (slab, headroom, name and a margin for the wood) clear of the others.
///
/// A bed that grows into a neighbour is the case this is built for, and it goes in three
/// steps so that only the beds in the way move, and each by the least it can:
///
/// 1. Placed beds claim their own cells, the biggest first (a bed that grew is more often
///    than not the bigger of the two, and a big bed is dearer to move), the earlier in
///    the listing on a tie. One whose cells are already claimed is set aside.
/// 2. Each bed set aside takes the nearest free cell round the one it was given. Every
///    bed that stayed already holds its cells, so it never lands on one nobody touched.
/// 3. Beds with no saved cell take the nearest free cell round the origin, in listing
///    order, so a new folder never bumps a bed the user placed.
///
/// A bed with no saved cell starts at the origin, and the cells round it are the same
/// for every such bed, so they are listed once and each bed resumes where the cells
/// that no bed can ever use end. A cell under a placed bed's claim, or whose top corner
/// is inside a placed reach, is one of those: a bed's own claim and reach always
/// contain its top corner, so it would overlap. Testing only the rest against the placed
/// beds, newest first, finds exactly the cell the plain search does (`place_reference`
/// in the tests) in time that grows with the beds, not with the cells they cover.
///
/// shortcut: the cells that are blocked but not dead (they only clash with a bed's
/// margin) are still tested against every placed bed, about 160,000 tests and 26 ms for
/// 100 folders; upgrade to a spatial grid over the placed reaches when a vault of
/// several hundred folders shows it.
fn place(garden: &Garden, sizes: &[(usize, usize)], reach: &[Rect], dx: f32, dy: f32) -> Vec<Cell> {
    let mut placer = Placer::new(sizes, reach, dx, dy);
    let (mut saved, unsaved): (Vec<usize>, Vec<usize>) = (0..garden.beds.len())
        .partition(|&bed| garden.positions.contains_key(&garden.beds[bed].folder));
    saved.sort_by_key(|&bed| (std::cmp::Reverse(claim_area(sizes[bed])), bed));
    let given = |bed: usize| garden.positions[&garden.beds[bed].folder];
    let mut set_aside = Vec::new();
    for bed in saved {
        if placer.free(bed, given(bed), true) {
            placer.settle(bed, given(bed));
        } else {
            set_aside.push(bed);
        }
    }
    for bed in set_aside {
        let cell = placer.nearest(bed, given(bed));
        placer.settle(bed, cell);
    }
    for bed in unsaved {
        let cell = placer.nearest_the_origin(bed);
        placer.settle(bed, cell);
    }
    placer.cells
}

/// The cells a bed claims: its slab and the margin tile on its front sides.
fn claim_area((cols, rows): (usize, usize)) -> usize {
    (cols + 1) * (rows + 1)
}

/// The beds placed so far and what they rule out for the rest.
struct Placer<'a> {
    sizes: &'a [(usize, usize)],
    reach: &'a [Rect],
    dx: f32,
    dy: f32,
    rooms: Vec<Rect>,
    held: Vec<[i32; 4]>,
    cells: Vec<Cell>,
    /// The cells round the origin, nearest first, grown a band at a time; `dead[k]` says no
    /// bed without a saved cell can stand on `ring[k]`; `at` finds a cell's `k`; `marked`
    /// holds the dead cells the ring has not reached yet.
    ring: Vec<Cell>,
    dead: Vec<bool>,
    at: HashMap<Cell, usize>,
    marked: HashSet<Cell>,
    bands: i32,
    /// Every cell of `ring` before it is dead.
    first: usize,
}

impl<'a> Placer<'a> {
    fn new(sizes: &'a [(usize, usize)], reach: &'a [Rect], dx: f32, dy: f32) -> Self {
        Self {
            sizes,
            reach,
            dx,
            dy,
            rooms: Vec::new(),
            held: Vec::new(),
            cells: vec![(0, 0); sizes.len()],
            ring: Vec::new(),
            dead: Vec::new(),
            at: HashMap::new(),
            marked: HashSet::new(),
            bands: 0,
            first: 0,
        }
    }

    /// Whether `bed` may stand on `cell`: its claim is clear of every placed bed's, and,
    /// unless it was given the cell, so is its reach.
    fn free(&self, bed: usize, cell: Cell, given: bool) -> bool {
        let mine = claim(cell, self.sizes[bed]);
        self.held.iter().rev().all(|other| clear(&mine, other))
            && (given
                || !self.rooms.iter().rev().any(|other| {
                    overlaps(other, &reach_at(&self.reach[bed], cell, self.dx, self.dy))
                }))
    }

    /// The nearest cell to `start` a bed that was given a cell may stand on instead.
    fn nearest(&self, bed: usize, start: Cell) -> Cell {
        (0..)
            .flat_map(band)
            .map(|(a, b)| (start.0 + a, start.1 + b))
            .find(|&cell| self.free(bed, cell, true))
            .unwrap_or(start)
    }

    /// The nearest cell to the origin a bed with no cell may stand on.
    fn nearest_the_origin(&mut self, bed: usize) -> Cell {
        let mut k = self.first;
        let mut leading = true;
        loop {
            while k >= self.ring.len() {
                for cell in band(self.bands) {
                    self.at.insert(cell, self.ring.len());
                    self.dead.push(self.marked.contains(&cell));
                    self.ring.push(cell);
                }
                self.bands += 1;
            }
            if self.dead[k] {
                if leading {
                    self.first = k + 1;
                }
            } else {
                leading = false;
                if self.free(bed, self.ring[k], false) {
                    return self.ring[k];
                }
            }
            k += 1;
        }
    }

    /// Put `bed` on `cell` for good.
    fn settle(&mut self, bed: usize, cell: Cell) {
        let room = reach_at(&self.reach[bed], cell, self.dx, self.dy);
        let claimed = claim(cell, self.sizes[bed]);
        for a in claimed[0]..claimed[2] {
            for b in claimed[1]..claimed[3] {
                self.kill((a, b));
            }
        }
        // The cells whose top corner is strictly inside the reach, by their screen
        // position: `down` is u + v and `side` is u - v, which share a parity.
        let (dx, dy) = (self.dx, self.dy);
        let (down_lo, down_hi) = ((room[1] / dy).floor() as i32, (room[3] / dy).ceil() as i32);
        let (side_lo, side_hi) = ((room[0] / dx).floor() as i32, (room[2] / dx).ceil() as i32);
        for down in down_lo..=down_hi {
            for side in side_lo..=side_hi {
                if (down + side) % 2 != 0 {
                    continue;
                }
                let corner = ((down + side) / 2, (down - side) / 2);
                let (x, y) = cell_top(corner, dx, dy);
                if room[0] < x && x < room[2] && room[1] < y && y < room[3] {
                    self.kill(corner);
                }
            }
        }
        self.rooms.push(room);
        self.held.push(claimed);
        self.cells[bed] = cell;
    }

    fn kill(&mut self, cell: Cell) {
        if self.marked.insert(cell)
            && let Some(&k) = self.at.get(&cell)
        {
            self.dead[k] = true;
        }
    }
}

/// A bed's reach with its top corner on `cell`.
fn reach_at(reach: &Rect, cell: Cell, dx: f32, dy: f32) -> Rect {
    let (x, y) = cell_top(cell, dx, dy);
    [x + reach[0], y + reach[1], x + reach[2], y + reach[3]]
}

impl Layout {
    /// Lay the garden out as a grid of beds: each is a squarish iso plot on its
    /// own tile cell, a tile clear of every other, so beds can be carried about
    /// without ever overlapping. Trees and loose grass then fill the floor between
    /// them, never on a bed or its label. `frozen` keeps the world's shift, so a
    /// bed can be dragged without the world sliding under the pointer.
    fn compute(garden: &Garden, rem: f32, frozen: Option<(f32, f32)>) -> Self {
        Self::compute_with(garden, rem, frozen, None)
    }

    /// This layout's world at another rem: a zoom moves no bed and no tree, so the cells
    /// and the wood it chose are kept, only scaled (the search for them is nearly all of a
    /// layout's cost), unless the saved cells moved.
    fn rescaled(&self, garden: &Garden, rem: f32) -> Self {
        let known = (self.placed_against == garden.positions && self.rem.is_some()).then_some(self);
        Self::compute_with(garden, rem, None, known)
    }

    fn compute_with(
        garden: &Garden,
        rem: f32,
        frozen: Option<(f32, f32)>,
        known: Option<&Layout>,
    ) -> Self {
        let dx = rem * scale::ISO_DX;
        let dy = rem * scale::ISO_DY;
        let bed_label = rem * scale::X6;
        let skirt = rem * scale::X2;
        // Air between the slab's skirt and its name.
        let gap = rem * scale::X1;
        // A bloom sits above the stem tip, and a nudged plant can stand half a tile back.
        let tip = rem * scale::X5 + dy * 0.5;
        // Room around the outermost beds for the wood.
        let pad = dx * 2.;

        struct Placed {
            cols: usize,
            rows: usize,
            cell: Cell,
            /// Plot, headroom, skirt and label around the top corner.
            rel: Rect,
            /// `rel` with a margin for the wood.
            reach: Rect,
            /// The label box, as an x offset from the top corner and a width.
            label: (f32, f32),
            top_x: f32,
            top_y: f32,
        }
        // Room for the bed's grove, which stands up to 1.8 tiles out.
        let half_gap = dx * 0.8;
        let mut placed = Vec::new();
        for bed in &garden.beds {
            let (cols, rows) = bed_size(bed.len);
            // Only stems taller than their distance from the top corner reach
            // above the plot, so only they need headroom.
            let headroom = (0..bed.len)
                .map(|k| {
                    stem_height(garden.plants[bed.start + k].size, rem) + tip
                        - (k % cols + k / cols + 1) as f32 * dy
                })
                .fold(0., f32::max);
            // The label hangs under the front corner, as wide as its text (an
            // estimate, so long names truncate) or the slab's narrower side.
            let chars = folder_label(&bed.folder).chars().count() + bed.len.to_string().len() + 3;
            let text_w = (chars as f32 * rem * 0.45).min(rem * scale::X32 * 1.75);
            let front = (cols as f32 - rows as f32) * dx;
            let half = ((cols.min(rows) as f32 + 0.15) * dx).max(text_w / 2.);
            let left = (-(rows as f32) * dx - dx * 0.15).min(front - half);
            let right = (cols as f32 * dx + dx * 0.15).max(front + half);
            let slab_bottom = (cols + rows) as f32 * dy + dy * 0.3 + skirt;
            // The top corner may be pushed up by dy * 0.4.
            let rel = [
                left,
                -(headroom + dy * 0.4),
                right,
                slab_bottom + gap + bed_label,
            ];
            placed.push(Placed {
                cols,
                rows,
                cell: (0, 0),
                rel,
                reach: [
                    rel[0] - half_gap,
                    rel[1] - half_gap,
                    rel[2] + half_gap,
                    rel[3] + half_gap,
                ],
                label: (front - half, half * 2.),
                top_x: 0.,
                top_y: 0.,
            });
        }
        let reach: Vec<Rect> = placed.iter().map(|placed| placed.reach).collect();
        let sizes: Vec<(usize, usize)> = placed
            .iter()
            .map(|placed| (placed.cols, placed.rows))
            .collect();
        // The layout to scale from, if it holds this garden's beds.
        let known = known.filter(|known| known.cells.len() == garden.beds.len());
        let cells = match known {
            Some(known) => known.cells.clone(),
            None => place(garden, &sizes, &reach, dx, dy),
        };
        let mut taken: Vec<Rect> = Vec::new();
        for (placed, &cell) in placed.iter_mut().zip(&cells) {
            placed.cell = cell;
            (placed.top_x, placed.top_y) = cell_top(cell, dx, dy);
            taken.push(reach_at(&placed.reach, cell, dx, dy));
        }

        let (min_x, min_y, max_x, max_y) = taken.iter().fold(
            (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
            |(x0, y0, x1, y1), rect| {
                (
                    x0.min(rect[0]),
                    y0.min(rect[1]),
                    x1.max(rect[2]),
                    y1.max(rect[3]),
                )
            },
        );
        let (shift_x, shift_y) = frozen.unwrap_or(if taken.is_empty() {
            (pad, pad)
        } else {
            (pad - min_x, pad - min_y)
        });
        let mut layout = Layout {
            width: if taken.is_empty() {
                pad * 2.
            } else {
                max_x + shift_x + pad
            },
            height: if taken.is_empty() {
                pad * 2.
            } else {
                max_y + shift_y + pad
            },
            shift: (shift_x, shift_y),
            cells: cells.clone(),
            placed_against: garden.positions.clone(),
            ..Layout::default()
        };

        for (bed, placed) in garden.beds.iter().zip(&placed) {
            let (top_x, top_y) = (placed.top_x + shift_x, placed.top_y + shift_y);
            let (cols, rows) = (placed.cols, placed.rows);
            let rel = placed.rel;
            layout.labels.push(BedLabel {
                name: folder_label(&bed.folder),
                count: bed.len,
                x: top_x + placed.label.0,
                y: top_y + rel[3] - bed_label,
                width: placed.label.1,
            });
            let plot = layout.plots.len();
            layout.plots.push(Plot {
                top_x,
                top_y,
                cell: placed.cell,
                cols,
                rows,
                count: bed.len,
                seed: bed.seed,
            });
            for k in 0..bed.len {
                let index = bed.start + k;
                let plant = &garden.plants[index];
                let (col, row) = (k % cols, k / cols);
                // The cell's centre, then a nudge of up to a quarter cell each way.
                let (u, v) = (col as f32 + 0.5, row as f32 + 0.5);
                let (nu, nv) = (
                    u + (jitter(plant.seed, 1) - 0.5) * 0.5,
                    v + (jitter(plant.seed, 2) - 0.5) * 0.5,
                );
                let base = top_y + (nu + nv) * dy;
                layout.spots.push(Spot {
                    index,
                    x: top_x + (nu - nv) * dx,
                    top: base - stem_height(plant.size, rem),
                    base,
                    cx: top_x + (u - v) * dx,
                    cy: top_y + (u + v) * dy,
                    col,
                    row,
                    plot,
                });
            }
        }

        // Trees belong to a bed: one per three notes and never none, scattered round
        // it. A pine is a folder that rested 30 days (no note in it edited), a round
        // tree one in use. Trees are painted before the beds, so a tree may stand behind any bed (its plants grow over
        // it) but never on or in front of one, never on a label, and canopies do not
        // touch, so batched fills never paint a back tree over a front one.
        let labels: Vec<Rect> = layout
            .labels
            .iter()
            .map(|label| [label.x, label.y, label.x + label.width, label.y + bed_label])
            .collect();
        let tree_fits = |x: f32, y: f32, r: f32| {
            let canopy = [x - r, y - r * 2.9, x + r, y + r * 0.4];
            if labels.iter().any(|label| overlaps(label, &canopy)) {
                return false;
            }
            layout.plots.iter().all(|plot| {
                let (u, v) = plot.uv(x, y, dx, dy);
                // Both back edges are lines of u = 0 and v = 0.
                let behind = u < -0.3 || v < -0.3;
                let clear = [0., 1.45, 2.9].iter().all(|up| {
                    [-r, 0., r]
                        .iter()
                        .all(|side| !plot.covers(x + side, y - r * up, dx, dy, 0.5))
                });
                clear || (behind && !plot.covers(x, y, dx, dy, 0.3))
            })
        };
        let mut trees = Vec::new();
        if let Some(known) = known {
            // The same wood on a world that grew or shrank by `k` and slid by the new shift.
            let k = rem / f32::from_bits(known.rem.unwrap_or_default());
            let (old_x, old_y) = known.shift;
            trees.extend(known.trees.iter().map(|tree| Tree {
                x: (tree.x - old_x) * k + shift_x,
                y: (tree.y - old_y) * k + shift_y,
                r: tree.r * k,
                pine: tree.pine,
            }));
        } else {
            let now = app_core::fs::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_nanos() as i64);
            let resting = 30 * 86_400 * 1_000_000_000_i64;
            let r = rem * scale::X4 * 0.9;
            for (bed, plot) in garden.beds.iter().zip(&layout.plots) {
                let newest = garden.plants[bed.start..bed.start + bed.len]
                    .iter()
                    .map(|plant| plant.mtime_ns)
                    .max()
                    .unwrap_or(0);
                let pine = now - newest > resting;
                // Each tree draws a spot round the bed's rim from the folder's hash: a
                // place on the perimeter, how far out (0.6 to 1.8 tiles) and a size within
                // 15%. A spot that would stand on a bed, in front of one, on a label or
                // under another canopy draws again, so every folder keeps its own grove.
                let (cols, rows) = (plot.cols as f32, plot.rows as f32);
                let rim = |along: f32, out: f32| {
                    if along < cols {
                        (along, -out)
                    } else if along < cols + rows {
                        (cols + out, along - cols)
                    } else if along < 2. * cols + rows {
                        (2. * cols + rows - along, rows + out)
                    } else {
                        (-out, 2. * (cols + rows) - along)
                    }
                };
                for tree in 0..bed.len.div_ceil(3) as u32 {
                    for draw in 0..12 {
                        let lane = |n: u32| jitter(bed.seed, 200 + tree * 64 + draw * 4 + n);
                        let (u, v) = rim(lane(0) * 2. * (cols + rows), 0.6 + lane(1) * 1.2);
                        let (x, y) = plot.at(u, v, dx, dy);
                        let r = r * (0.85 + lane(2) * 0.3);
                        let crowded = trees.iter().any(|other: &Tree| {
                            let (ex, ey) = (
                                (other.x - x) / (other.r + r),
                                (other.y - y) / ((other.r + r) * 1.4),
                            );
                            ex * ex + ey * ey < 1.
                        });
                        if !crowded && tree_fits(x, y, r) {
                            trees.push(Tree { x, y, r, pine });
                            break;
                        }
                    }
                }
            }
        }
        trees.sort_by(|a, b| a.y.total_cmp(&b.y));
        layout.trees = trees;

        let mut paint_order: Vec<usize> = (0..layout.spots.len()).collect();
        // Back to front: bed by bed, the nearer bed last, then by where each plant
        // really stands, nudges included. Beds never overlap, so painting bed by
        // bed is safe; the centre's depth orders any two that touch on screen.
        let depth = |plot: usize| {
            let plot = &layout.plots[plot];
            (plot.cell.0 + plot.cell.1) * 2 + (plot.cols + plot.rows) as i32
        };
        paint_order.sort_by(|&a, &b| {
            let (a, b) = (&layout.spots[a], &layout.spots[b]);
            (depth(a.plot).cmp(&depth(b.plot)))
                .then(a.plot.cmp(&b.plot))
                .then(a.base.total_cmp(&b.base))
                .then(a.x.total_cmp(&b.x))
        });
        layout.paint_order = paint_order;
        layout.rem = Some(rem.to_bits());
        layout
    }

    /// A world point in tile units, from the world's own origin (the inverse of
    /// `cell_top` plus the shift), so it does not depend on any one bed.
    fn tiles(&self, x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
        let (a, b) = ((x - self.shift.0) / dx, (y - self.shift.1) / dy);
        ((a + b) / 2., (b - a) / 2.)
    }

    /// The bed whose slab lies under a world point.
    fn bed_at(&self, x: f32, y: f32, dx: f32, dy: f32) -> Option<usize> {
        self.plots
            .iter()
            .position(|plot| plot.covers(x, y, dx, dy, 0.))
    }

    /// Whether bed `bed` could stand on `cell`: no cell shared with another bed
    /// and a tile of ground between them.
    fn fits(&self, bed: usize, cell: Cell) -> bool {
        let Some(own) = self.plots.get(bed) else {
            return false;
        };
        let mine = claim(cell, (own.cols, own.rows));
        self.plots.iter().enumerate().all(|(index, other)| {
            index == bed || clear(&mine, &claim(other.cell, (other.cols, other.rows)))
        })
    }

    fn spot(&self, index: usize) -> Option<&Spot> {
        self.spots.get(index).filter(|spot| spot.index == index)
    }

    /// The plant in a direction: the nearest plant centre in that screen
    /// direction, so arrows follow what is seen. A first key press starts at
    /// the nearest end of the garden.
    fn step(&self, current: Option<usize>, key: &str, count: usize) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let Some(current) = current else {
            return match key {
                "right" | "down" => Some(0),
                "left" | "up" => Some(count - 1),
                _ => None,
            };
        };
        let current = current.min(count - 1);
        let Some(here) = self.spot(current) else {
            return match key {
                "left" | "up" => current.checked_sub(1),
                "right" | "down" => Some((current + 1).min(count - 1)),
                _ => None,
            };
        };
        let (dir_x, dir_y) = match key {
            "right" => (1., 0.),
            "left" => (-1., 0.),
            "down" => (0., 1.),
            "up" => (0., -1.),
            _ => return None,
        };
        let (hx, hy) = (here.cx, here.cy);
        // Score in the direction half-plane; on a tie both iso axes descend, so
        // the axis preference keeps the four keys pointing at different plants.
        let axis_pref = |spot: &Spot| match key {
            "down" => spot.row as i32 - here.row as i32,
            "up" => here.row as i32 - spot.row as i32,
            "right" => spot.col as i32 - here.col as i32,
            _ => here.col as i32 - spot.col as i32,
        };
        self.spots
            .iter()
            .filter(|spot| spot.index != current)
            .filter_map(|spot| {
                let (dx, dy) = (spot.cx - hx, spot.cy - hy);
                let primary = dx * dir_x + dy * dir_y;
                (primary > 0.).then_some((
                    (dx * dir_y - dy * dir_x).abs() * 2. + primary,
                    primary,
                    -axis_pref(spot),
                    spot.index,
                ))
            })
            .min_by(|a, b| {
                a.0.total_cmp(&b.0)
                    .then_with(|| a.1.total_cmp(&b.1))
                    .then_with(|| a.2.cmp(&b.2))
            })
            .map_or(Some(current), |best| Some(best.3))
    }

    /// The plant under the point: the front-most tile diamond or stem column.
    fn hit(&self, x: f32, y: f32, rem: f32) -> Option<usize> {
        let (slot, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
        self.paint_order.iter().rev().find_map(|&position| {
            let spot = &self.spots[position];
            let (dx, below) = (x - spot.x, y - spot.base);
            ((dx.abs() / slot + below.abs() / dy <= 1.)
                || (dx.abs() <= rem * 0.4 && y >= spot.top - rem * 0.4 && y <= spot.base))
                .then_some(spot.index)
        })
    }
}

/// A note's length sets the stem on a log scale, so a 200-byte note and a
/// 10 KB note are visibly different without one huge file owning the bed.
fn stem_height(size: u64, rem: f32) -> f32 {
    let growth = ((size as f32).ln_1p() / (16. * 1024f32).ln_1p()).clamp(0., 1.);
    // Capped at X12, two rows, so a tall plant cannot swallow the rows behind it.
    rem * (scale::X5 + growth * (scale::X12 - scale::X5))
}

/// Deterministic 0..1 from a seed and a lane (a splitmix64 finaliser), so every
/// plant, bed and tuft keeps its place across frames and reloads.
fn jitter(seed: u64, lane: u32) -> f32 {
    let mut z = seed.wrapping_add((u64::from(lane) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

const DAYLIGHT_TICK: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Clone, Copy)]
pub(super) struct PlantColors {
    pub(super) green: Hsla,
    pub(super) gray: Hsla,
    pub(super) border: Hsla,
    pub(super) accent: Hsla,
    /// The flower heads, by [`Kind`]: rose, lily, sunflower.
    pub(super) bloom: [Hsla; 3],
    /// The pane's own fill; painted under the world only when the day tints it.
    pub(super) background: Hsla,
    pub(super) day: Daylight,
}

impl PlantColors {
    /// The Garden's colours from the theme's roles, in `day`'s light once graded.
    pub(super) fn of(theme: &gpui_kit::component::Theme, day: Daylight) -> Self {
        Self {
            green: theme.colors.success,
            gray: theme.muted_foreground,
            border: theme.border,
            accent: crate::theme::accent(theme),
            // A rose is red, a lily lilac, a sunflower yellow: the theme's own hues
            // (the light variants where the plain one is too dark to be sunny).
            bloom: [
                theme.colors.red,
                theme.colors.magenta_light,
                theme.colors.yellow_light,
            ],
            background: theme.background,
            day,
        }
    }

    /// What the hour's shadows are painted in over this ground.
    pub(super) fn shadow(self) -> Hsla {
        self.day.shadow(self.background)
    }

    /// The same colours as the hour lights them. The world takes the hour (beds and
    /// outlines in full, what grows most of it), the pane under it and the accent
    /// only a touch.
    pub(super) fn graded(self) -> Self {
        let day = self.day;
        Self {
            green: day.grade(self.green, Role::Foliage),
            gray: day.grade(self.gray, Role::Foliage),
            border: day.grade(self.border, Role::Soil),
            accent: day.grade(self.accent, Role::Accent),
            bloom: self.bloom.map(|color| day.grade(color, Role::Foliage)),
            background: day.grade(self.background, Role::Ground),
            day,
        }
    }
}

impl Shell {
    /// Open or return to the Garden tab and refresh it from the index.
    pub(super) fn show_garden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.open_garden_tab(window, cx);
        self.ensure_garden(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Something the Garden shows may have changed (a save, a rename, a new note, a change
    /// on disk): every Garden, in any window, reads again the next time it is looked at.
    pub(super) fn garden_changed(cx: &mut App) {
        cx.default_global::<VaultEpoch>().0 += 1;
    }

    fn vault_epoch(cx: &App) -> u64 {
        cx.try_global::<VaultEpoch>().map_or(0, |epoch| epoch.0)
    }

    /// Read the Garden only when what it holds is older than the vault; a visit to a
    /// current one, in a tab, a split or a torn-off window, costs nothing.
    pub(super) fn ensure_garden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let epoch = Self::vault_epoch(cx);
        if self
            .garden_view()
            .is_some_and(|view| view.epoch != Some(epoch))
        {
            self.load_garden(window, cx);
        }
    }

    /// The light the Garden is in: the clock or the pinned time, at the set strength.
    pub(super) fn daylight(&self) -> Daylight {
        let minutes = match self.garden_time {
            app_runtime::GardenTime::At(minutes) => minutes,
            app_runtime::GardenTime::Auto => local_minutes(),
        };
        Daylight::at(minutes, self.garden_daylight)
    }

    /// Step the Garden's time of day (auto, dawn, day, golden, dusk, night) and
    /// remember it in settings.json.
    pub(super) fn cycle_garden_time(&mut self, cx: &mut Context<Self>) {
        self.garden_time = self.garden_time.next();
        let time = self.garden_time;
        if let Some(Err(error)) = self
            .app_paths
            .as_ref()
            .map(|paths| paths.save_garden_time(self.vault_root(), time))
        {
            tracing::warn!(%error, "garden time changed, but settings.json was not updated");
            self.show_notice(
                Notice::danger(format!(
                    "Garden time changed for now, but settings.json was not updated: {error}"
                )),
                cx,
            );
        } else {
            self.show_notice(
                Notice::info(format!("Garden time: {}", time.as_string())),
                cx,
            );
        }
        cx.notify();
    }

    /// Repaint the Garden once a minute while it is in front and follows the clock.
    /// The light moves slowly, so a minute is invisible; a pinned time never ticks.
    pub(super) fn start_daylight_tick(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DAYLIGHT_TICK).await;
                let alive = this.update(cx, |shell, cx| {
                    if shell.garden_selected()
                        && shell.garden_time == app_runtime::GardenTime::Auto
                        && shell.garden_daylight > 0
                    {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Query notes, links and their resolved edges off the UI thread, and lay the world
    /// out there too, so the first frame after the load only paints.
    pub(super) fn load_garden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.garden_load_id = self.garden_load_id.wrapping_add(1);
        let load_id = self.garden_load_id;
        let epoch = Self::vault_epoch(cx);
        // The rem the render will ask for: the window's, scaled by the Garden's own zoom.
        let rem = f32::from(window.rem_size()) * self.garden_view().map_or(1., |view| view.zoom);
        let Some((vault, index_path)) = self
            .vault
            .as_ref()
            .map(|view| (view.vault.clone(), self.index_path.clone()))
        else {
            if let Some(view) = self.garden_view_mut() {
                let garden = Garden {
                    plants: Vec::new(),
                    beds: Vec::new(),
                    adjacency: Vec::new(),
                    positions: BTreeMap::new(),
                };
                let layout = Layout::compute(&garden, rem, None);
                view.set(Ok((garden, layout)), epoch);
            }
            cx.notify();
            return;
        };
        if let Some(view) = self.garden_view_mut() {
            // A load for this epoch is on its way: no second one until the vault moves.
            view.epoch = Some(epoch);
            if !matches!(view.state, GardenLoad::Loaded(_)) {
                view.state = GardenLoad::Loading;
            }
        }
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let index = pane_index(&vault, index_path.as_deref())?;
                    let notes = index.note_summaries().map_err(|error| error.to_string())?;
                    let edges = index.link_edges().map_err(|error| error.to_string())?;
                    let mut garden = Garden::build(notes, edges);
                    garden.positions = app_runtime::garden::load(vault.root());
                    let layout = Layout::compute(&garden, rem, None);
                    Ok((garden, layout))
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.garden_load_id != load_id {
                    return;
                }
                if let Some(view) = shell.garden_view_mut() {
                    view.set(result, epoch);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The wind the Garden stands in: the day's, now, unless it is switched off in View or
    /// the platform asks for reduced motion, when the air is dead.
    fn garden_wind(&self, cx: &App) -> Wind {
        if self.layout.garden_wind && !cx.reduce_motion() {
            Wind::now()
        } else {
            Wind::still()
        }
    }

    /// What the Legend calls the wind: its strength, or why there is none.
    fn wind_label(&self, wind: Wind) -> &'static str {
        if self.layout.garden_wind {
            wind.name()
        } else {
            "Off"
        }
    }

    /// The Garden surface: bed labels and a canvas that paints the rest.
    pub(super) fn garden_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(view) = self.garden_view() else {
            return div().into_any_element();
        };
        // The wind this frame; while it moves a loaded world in a window someone is using,
        // ask for the next frame. An inactive window keeps its last picture and costs
        // nothing; the first render after it is active again starts the loop.
        let wind = self.garden_wind(cx);
        if wind.moving() && window.is_window_active() && matches!(view.state, GardenLoad::Loaded(_))
        {
            view.wind_loop.request(cx);
        }
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let colors = PlantColors::of(theme, self.daylight()).graded();
        // `ui_rem` sizes the chrome; `rem` the world, which the garden's zoom scales.
        let ui_rem = f32::from(window.rem_size());
        let rem = ui_rem * view.zoom;
        match &view.state {
            GardenLoad::Loading => {
                centered_message("garden-loading", "Loading garden…".to_owned(), muted)
                    .into_any_element()
            }
            GardenLoad::Error(error) => {
                view_error("garden-error", error.clone(), cx, |this, window, cx| {
                    this.load_garden(window, cx);
                })
            }
            GardenLoad::Loaded(garden) if garden.plants.is_empty() => {
                let actions = vec![
                    Button::new("garden-new-note")
                        .label("New note")
                        .small()
                        .ghost()
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.new_note_prompt(&NewNote, window, cx);
                        }))
                        .into_any_element(),
                ];
                centered_hint_message(
                    "garden-empty",
                    "No plants yet".to_owned(),
                    "Every note grows a plant here.".to_owned(),
                    cx,
                    actions,
                )
                .into_any_element()
            }
            GardenLoad::Loaded(garden) => {
                if view.layout.borrow().rem != Some(rem.to_bits()) {
                    let next = view.layout.borrow().rescaled(garden.as_ref(), rem);
                    *view.layout.borrow_mut() = next;
                }
                let (pan_x, pan_y) = view.pan();
                // Arranging is about beds: no plant is pointed at or opened.
                let selected = if view.arranging {
                    None
                } else {
                    view.hover.or(view.focus)
                };
                let arrange = view.arranging.then(|| Arrange {
                    danger: theme.colors.danger,
                    held: view.bed_drag.as_ref().map(|held| held.bed),
                    refused: view
                        .bed_drag
                        .as_ref()
                        .and_then(|held| held.blocked.map(|cell| (held.bed, cell))),
                });
                let foreground = theme.foreground;
                let layout = view.layout.clone();
                let bounds = view.bounds.clone();
                let paint_garden = garden.clone();
                let dragging = view.drag.as_ref().is_some_and(|drag| drag.moved);

                let mut content = div()
                    .id("garden")
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .map(|garden| {
                        if dragging || view.bed_drag.is_some() {
                            garden.cursor_grabbing()
                        } else if view.arranging {
                            garden.cursor_grab()
                        } else if view.hover.is_some() {
                            garden.cursor_pointer()
                        } else {
                            garden
                        }
                    })
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if !*hovered
                            && let Some(view) = this.garden_view_mut()
                            && view.hover.take().is_some()
                        {
                            cx.notify();
                        }
                    }))
                    .on_mouse_move(
                        cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                            let Some(view) = this.garden_view_mut() else {
                                return;
                            };
                            if view.bed_drag.is_some() {
                                // A release outside the pane (or over the legend) never
                                // reached us: the bed lands where it last fitted.
                                if event.pressed_button == Some(MouseButton::Left) {
                                    this.garden_carry(event.position, rem, cx);
                                } else {
                                    this.garden_drop(rem, cx);
                                }
                                return;
                            }
                            if event.pressed_button == Some(MouseButton::Left)
                                && let Some(drag) = &mut view.drag
                            {
                                let delta = event.position - drag.from;
                                let (x, y) = (f32::from(delta.x), f32::from(delta.y));
                                // A few pixels of hand shake is still a click.
                                if !drag.moved && x.hypot(y) > ui_rem * scale::X1 {
                                    drag.moved = true;
                                }
                                if drag.moved {
                                    let pan = (drag.pan.0 + x, drag.pan.1 + y);
                                    this.garden_aim(pan, window, cx);
                                }
                                return;
                            }
                            // A release outside the pane never reached us.
                            view.drag = None;
                            let hit = if view.arranging {
                                None
                            } else {
                                view.hit_at(event.position, rem)
                            };
                            if view.hover != hit {
                                view.hover = hit;
                                cx.notify();
                            }
                        }),
                    )
                    // The wheel and the touchpad look around; the pointer stays put
                    // while the world moves, so the hover goes with it.
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                        let delta = event.delta.pixel_delta(window.line_height());
                        // Ctrl (or Cmd) and the wheel zoom, as in the drawing tab; a
                        // touchpad pinch often arrives this way too.
                        if event.modifiers.control || event.modifiers.platform {
                            let factor =
                                (f32::from(delta.y) * super::drawing::ZOOM_PER_PIXEL).exp();
                            this.garden_zoom(factor, Some(event.position), window, cx);
                        } else {
                            this.garden_pan_by(
                                (f32::from(delta.x), f32::from(delta.y)),
                                window,
                                cx,
                            );
                        }
                    }))
                    .on_pinch(cx.listener(|this, event: &PinchEvent, window, cx| {
                        let factor = (1. + event.delta).max(0.1);
                        this.garden_zoom(factor, Some(event.position), window, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                            if this.garden_grab(event.position, rem, cx) {
                                return;
                            }
                            if let Some(view) = this.garden_view_mut() {
                                view.drag = Some(Drag {
                                    from: event.position,
                                    pan: view.heading(),
                                    moved: false,
                                });
                            }
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseUpEvent, window, cx| {
                            if this.garden_drop(rem, cx) {
                                return;
                            }
                            let path = this.garden_view_mut().and_then(|view| {
                                let drag = view.drag.take()?;
                                if drag.moved || view.arranging {
                                    cx.notify();
                                    return None;
                                }
                                let hit = view.hit_at(event.position, rem)?;
                                view.focus = Some(hit);
                                match &view.state {
                                    GardenLoad::Loaded(garden) => {
                                        garden.plants.get(hit).map(|plant| plant.path.clone())
                                    }
                                    _ => None,
                                }
                            });
                            // Ctrl-click opens a new tab, as it does in the tree.
                            match path {
                                Some(path) if event.modifiers.secondary(cx) => {
                                    if super::tree::note_listed(this, &path) {
                                        this.open_note(path, OpenMode::NewTab, window, cx);
                                    }
                                }
                                Some(path) => {
                                    this.open_vault_note(&path, window, cx);
                                }
                                None => {}
                            }
                        }),
                    )
                    .child(
                        canvas(
                            move |canvas_bounds, window, _| {
                                let mut stored = bounds.borrow_mut();
                                // The pan centres on the pane's size, so a new size
                                // needs one more frame to place the labels with it.
                                if stored.map(|old| old.size) != Some(canvas_bounds.size) {
                                    window.refresh();
                                }
                                *stored = Some(canvas_bounds);
                            },
                            move |bounds, _, window, _| {
                                let origin =
                                    point(bounds.origin.x + px(pan_x), bounds.origin.y + px(pan_y));
                                // The pane in world pixels: only marks that reach it are built.
                                let (w, h) =
                                    (f32::from(bounds.size.width), f32::from(bounds.size.height));
                                paint(
                                    &layout.borrow(),
                                    &paint_garden,
                                    colors,
                                    Marks {
                                        selected,
                                        arrange: arrange.as_ref(),
                                        wind,
                                    },
                                    origin,
                                    [-pan_x, -pan_y, -pan_x + w, -pan_y + h],
                                    window,
                                );
                            },
                        )
                        .absolute()
                        .size_full(),
                    );

                {
                    let layout = view.layout.borrow();
                    // Labels off the pane are never built; before the first paint
                    // the pane's size is unknown, so all stay.
                    let pane = view
                        .viewport()
                        .map_or([f32::MIN, f32::MIN, f32::MAX, f32::MAX], |(w, h)| {
                            [-pan_x, -pan_y, -pan_x + w, -pan_y + h]
                        });
                    for label in layout.labels.iter().filter(|label| {
                        overlaps(
                            &[
                                label.x,
                                label.y,
                                label.x + label.width,
                                label.y + rem * scale::X6,
                            ],
                            &pane,
                        )
                    }) {
                        content = content.child(bed_label_element(
                            label,
                            (pan_x, pan_y),
                            rem,
                            foreground,
                            muted,
                        ));
                    }
                    // Only the selection is named, in a chip above its tip, so no
                    // resting text paints over a plant; the status bar says it too.
                    // The wrapper centres the chip on the stem, as wide as the pane
                    // allows around it.
                    if let Some(spot) = selected.and_then(|index| layout.spot(index)) {
                        let x = spot.x + pan_x;
                        let pane = view.viewport().map_or(layout.width, |(width, _)| width);
                        let width = (2. * x.min(pane - x))
                            .clamp(ui_rem * scale::X8, ui_rem * scale::X32 * 2.5);
                        content = content.child(
                            div()
                                .absolute()
                                .left(px(x - width / 2.))
                                .top(px(spot.top + pan_y - ui_rem * (scale::X6 + scale::X3)))
                                .w(px(width))
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .min_w_0()
                                        .h(px(ui_rem * scale::X6))
                                        .px_2()
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .bg(theme.popover)
                                        .border_1()
                                        .border_color(theme.border)
                                        .text_color(foreground)
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .child(garden.plants[spot.index].title.clone()),
                                        ),
                                ),
                        );
                    }
                }
                content
                    .child(self.garden_legend(
                        view.legend_hidden,
                        view.arranging,
                        colors,
                        ui_rem,
                        self.wind_label(wind),
                        cx,
                    ))
                    .into_any_element()
            }
        }
    }

    /// Keyboard focus stays in the garden while a plant is selected.
    /// Shift+arrows look around; plain arrows walk plants and the view follows.
    pub(super) fn garden_key(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((state, focus)) = self
            .garden_view()
            .map(|view| (view.state.clone(), view.focus))
        else {
            return;
        };
        let GardenLoad::Loaded(garden) = state else {
            return;
        };
        let count = garden.plants.len();
        if key == "escape" {
            // One step back at a time: the bed in hand, then arranging. The tab is the
            // user's to close (its x, Ctrl+W); Escape never takes the Garden away.
            match self.garden_view_mut() {
                Some(view) if view.bed_drag.is_some() => {
                    view.cancel_carry();
                    cx.notify();
                }
                Some(view) if view.arranging => self.garden_toggle_arrange(cx),
                _ => {}
            }
            return;
        }
        // An empty garden has nowhere to move; arrows and Enter leave it open.
        if count == 0 {
            return;
        }
        match key {
            "m" => self.garden_toggle_arrange(cx),
            "=" | "+" | "plus" => self.garden_zoom(ZOOM_STEP, None, window, cx),
            "-" | "minus" => self.garden_zoom(1. / ZOOM_STEP, None, window, cx),
            "0" => {
                let zoom = self.garden_view().map_or(1., |view| view.zoom);
                self.garden_zoom(1. / zoom, None, window, cx);
            }
            "left" | "right" | "up" | "down" if shift => {
                let step = f32::from(window.rem_size()) * scale::ISO_DX * 2.;
                let (x, y) = match key {
                    "left" => (step, 0.),
                    "right" => (-step, 0.),
                    "up" => (0., step),
                    _ => (0., -step),
                };
                self.garden_pan_by((x, y), window, cx);
            }
            "enter" => {
                if let Some(plant) = focus.and_then(|index| garden.plants.get(index)) {
                    let path = plant.path.clone();
                    self.open_vault_note(&path, window, cx);
                }
            }
            "left" | "right" | "up" | "down" => {
                let next = self
                    .garden_view()
                    .and_then(|view| view.layout.borrow().step(focus, key, count))
                    .filter(|index| *index < count);
                if let Some(next) = next {
                    if let Some(view) = self.garden_view_mut() {
                        // A resting mouse must not keep highlighting a plant the
                        // keyboard has already left.
                        view.hover = None;
                        view.focus = Some(next);
                    }
                    if let Some(to) = self.reveal_garden_plant(next, window) {
                        self.garden_aim(to, window, cx);
                    }
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    /// The pan a keyboard-selected plant, its tile and its name chip need to come
    /// into view, measured from where the pan is heading.
    fn reveal_garden_plant(&mut self, index: usize, window: &Window) -> Option<(f32, f32)> {
        let ui_rem = f32::from(window.rem_size());
        let view = self.garden_view_mut()?;
        let rem = ui_rem * view.zoom;
        let (Some((width, height)), Some(spot)) = (view.viewport(), {
            let layout = view.layout.borrow();
            layout.spot(index).map(|spot| (spot.x, spot.top, spot.base))
        }) else {
            return None;
        };
        let (x, top, base) = spot;
        let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
        let margin = ui_rem * scale::X4;
        let axis = |pan: f32, low: f32, high: f32, view: f32| {
            if low + pan < margin {
                margin - low
            } else if high + pan > view - margin {
                view - margin - high
            } else {
                pan
            }
        };
        let heading = view.heading();
        let chip = ui_rem * (scale::X6 + scale::X3);
        Some((
            axis(heading.0, x - dx, x + dx, width),
            axis(heading.1, top - chip, base + dy, height),
        ))
    }

    /// Scale the world by `factor`, keeping the point under `at` (a window
    /// position; the pane's middle when `None`) where it is. The layout is
    /// rebuilt here so the pan is clamped against the new size.
    pub(super) fn garden_zoom(
        &mut self,
        factor: f32,
        at: Option<Point<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ui_rem = f32::from(window.rem_size());
        let Some(view) = self.garden_view_mut() else {
            return;
        };
        let GardenLoad::Loaded(garden) = &view.state else {
            return;
        };
        let garden = garden.clone();
        let zoom = (view.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        if (zoom - view.zoom).abs() < 1e-4 {
            return;
        }
        let (Some(bounds), Some((width, height))) = (*view.bounds.borrow(), view.viewport()) else {
            return;
        };
        let anchor = at.map_or((width / 2., height / 2.), |at| {
            (
                f32::from(at.x - bounds.origin.x),
                f32::from(at.y - bounds.origin.y),
            )
        });
        let pan = zoom_pan(view.heading(), anchor, zoom / view.zoom);
        view.zoom = zoom;
        view.target = None;
        view.hover = None;
        let next = view.layout.borrow().rescaled(&garden, ui_rem * zoom);
        *view.layout.borrow_mut() = next;
        view.pan_to(pan);
        cx.notify();
    }

    /// Pan the world by `by` from where it is heading.
    pub(super) fn garden_pan_by(
        &mut self,
        by: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(heading) = self.garden_view().map(GardenView::heading) else {
            return;
        };
        self.garden_aim((heading.0 + by.0, heading.1 + by.1), window, cx);
    }

    /// Send the pan to `to`. Wheel, touchpad, drag and keys all land here and the
    /// view eases after them on the clock (a little lag, so uneven input and slow
    /// frames still read as one steady glide). Without Smooth scrolling, or with
    /// reduced motion, the pan jumps.
    pub(super) fn garden_aim(
        &mut self,
        to: (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let smooth = self.layout.smooth_scroll && !cx.reduce_motion();
        let Some(view) = self.garden_view_mut() else {
            return;
        };
        view.hover = None;
        cx.notify();
        if !smooth {
            view.target = None;
            view.pan_to(to);
            return;
        }
        view.aim(to);
        if view.following {
            return;
        }
        view.following = true;
        let shell = cx.entity();
        motion::follow(
            window,
            Rc::new(move |share, cx| {
                shell.update(cx, |this, cx| {
                    let Some(view) = this.garden_view_mut() else {
                        return false;
                    };
                    let Some(target) = view.target else {
                        view.following = false;
                        return false;
                    };
                    let (next, arrived) = follow_step(view.pan(), target, share);
                    view.pan_to(next);
                    if arrived {
                        view.target = None;
                        view.following = false;
                    }
                    view.hover = None;
                    cx.notify();
                    !arrived
                })
            }),
        );
    }

    /// Arrange mode on or off. Leaving it drops a bed in hand where it started.
    pub(super) fn garden_toggle_arrange(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.garden_view_mut() else {
            return;
        };
        view.arranging = !view.arranging;
        view.hover = None;
        view.drag = None;
        view.cancel_carry();
        cx.notify();
    }

    /// A press in arrange mode: pick up the bed under the pointer. False when
    /// nothing was picked up, so the press pans as it always did.
    pub(super) fn garden_grab(
        &mut self,
        position: Point<Pixels>,
        rem: f32,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(view) = self.garden_view_mut().filter(|view| view.arranging) else {
            return false;
        };
        let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
        let Some((x, y)) = view.world_at(position) else {
            return false;
        };
        let grabbed = {
            let layout = view.layout.borrow();
            layout.bed_at(x, y, dx, dy).map(|bed| {
                let (u, v) = layout.tiles(x, y, dx, dy);
                let cell = layout.plots[bed].cell;
                // Every bed where it stands now, so only the carried one changes.
                let standing: BTreeMap<String, Cell> = layout
                    .plots
                    .iter()
                    .enumerate()
                    .filter_map(|(index, plot)| {
                        Some((view.bed_folder(index)?.to_owned(), plot.cell))
                    })
                    .collect();
                (bed, (u - cell.0 as f32, v - cell.1 as f32), standing)
            })
        };
        let Some((bed, grab, standing)) = grabbed else {
            return false;
        };
        let Some(garden) = view.garden_mut() else {
            return false;
        };
        let before = std::mem::replace(&mut garden.positions, standing);
        view.bed_drag = Some(BedDrag {
            bed,
            grab,
            before,
            blocked: None,
            moved: false,
        });
        cx.notify();
        true
    }

    /// The pointer moves with a bed in hand: it follows cell by cell, and a cell
    /// it cannot have is marked instead of entered.
    pub(super) fn garden_carry(
        &mut self,
        position: Point<Pixels>,
        rem: f32,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.garden_view_mut() else {
            return;
        };
        let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
        let (Some((x, y)), Some(drag)) = (view.world_at(position), view.bed_drag.as_ref()) else {
            return;
        };
        let (bed, grab, blocked) = (drag.bed, drag.grab, drag.blocked);
        let (target, standing, fits, shift) = {
            let layout = view.layout.borrow();
            let (u, v) = layout.tiles(x, y, dx, dy);
            let target = ((u - grab.0).round() as i32, (v - grab.1).round() as i32);
            (
                target,
                layout.plots.get(bed).map(|plot| plot.cell),
                layout.fits(bed, target),
                layout.shift,
            )
        };
        let Some(standing) = standing else {
            return;
        };
        if target == standing {
            if blocked.is_some() {
                view.set_blocked(None);
                cx.notify();
            }
            return;
        }
        if !fits {
            if blocked != Some(target) {
                view.set_blocked(Some(target));
                cx.notify();
            }
            return;
        }
        let Some(folder) = view.bed_folder(bed).map(str::to_owned) else {
            return;
        };
        if let Some(garden) = view.garden_mut() {
            garden.positions.insert(folder, target);
        }
        view.relayout(rem, Some(shift));
        if let Some(drag) = &mut view.bed_drag {
            drag.moved = true;
            drag.blocked = None;
        }
        cx.notify();
    }

    /// The bed is let go: the world re-centres on its beds without the picture
    /// moving, and the garden is saved if anything moved. False with no bed in hand.
    pub(super) fn garden_drop(&mut self, rem: f32, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.garden_view_mut() else {
            return false;
        };
        let Some(drag) = view.bed_drag.take() else {
            return false;
        };
        cx.notify();
        if !drag.moved {
            if let Some(garden) = view.garden_mut() {
                garden.positions = drag.before;
            }
            return true;
        }
        let (was, pan) = (view.layout.borrow().shift, view.pan());
        view.relayout(rem, None);
        let now = view.layout.borrow().shift;
        view.target = None;
        view.pan_to((pan.0 + was.0 - now.0, pan.1 + was.1 - now.1));
        let beds = match &view.state {
            GardenLoad::Loaded(garden) => garden.positions.clone(),
            _ => return true,
        };
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            return true;
        };
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_spawn(async move { app_runtime::garden::save(&root, &beds) })
                .await;
            if let Err(error) = saved {
                let _ = this.update(cx, |shell, cx| {
                    shell.show_notice(
                        Notice::danger(format!("Could not save the garden layout: {error}")),
                        cx,
                    );
                });
            }
        })
        .detach();
        true
    }

    /// Name, reference count and last edit for the hovered or focused plant.
    pub(super) fn garden_status(&self, window: &Window) -> Option<Vec<String>> {
        if !self.garden_selected() {
            return None;
        }
        let view = self.garden_view()?;
        let GardenLoad::Loaded(garden) = &view.state else {
            return Some(vec!["Garden".to_owned()]);
        };
        let selected = view
            .hover
            .or(view.focus)
            .and_then(|index| garden.plants.get(index));
        if view.arranging {
            return Some(vec![
                "Arranging".to_owned(),
                count_label(garden.beds.len(), "bed"),
            ]);
        }
        Some(match selected {
            Some(plant) => vec![
                status_title(&plant.title, window),
                count_label(plant.in_refs, "reference"),
                edited_label(plant.mtime_ns),
            ],
            None => vec![count_label(garden.plants.len(), "plant")],
        })
    }
}

impl GardenView {
    /// Whether the wind has a repaint waiting.
    #[cfg(test)]
    pub(super) fn wind_pending(&self) -> bool {
        self.wind_loop.pending()
    }

    /// Take a load result. A reload can renumber plants (a new note, a rename),
    /// so the keyboard selection follows its note's path, not its old index;
    /// the next mouse move finds the hover again. The pan stays where it was.
    fn set(&mut self, result: Result<(Garden, Layout), String>, epoch: u64) {
        let focused = match &self.state {
            GardenLoad::Loaded(garden) => self
                .focus
                .and_then(|index| garden.plants.get(index))
                .map(|plant| plant.path.clone()),
            _ => None,
        };
        // Where the world stood on screen, for as long as it is the same world at the same
        // scale: a bed that grows (a new note) can reach further left or up, and the origin
        // of the whole world moves with it.
        let stood = match &self.state {
            GardenLoad::Loaded(_) => {
                let layout = self.layout.borrow();
                layout.rem.map(|rem| (rem, layout.shift))
            }
            _ => None,
        };
        let stood = stood.map(|(rem, shift)| (rem, shift, self.pan()));
        self.hover = None;
        self.focus = None;
        self.drag = None;
        self.bed_drag = None;
        self.state =
            match result {
                Ok((garden, layout)) => {
                    self.focus = focused
                        .and_then(|path| garden.plants.iter().position(|plant| plant.path == path));
                    // Laid out with the load; if the zoom moved meanwhile the render's rem no
                    // longer matches and it lays out again.
                    let slide = stood.filter(|(rem, ..)| layout.rem == Some(*rem)).map(
                        |(_, shift, pan)| (shift.0 - layout.shift.0, shift.1 - layout.shift.1, pan),
                    );
                    *self.layout.borrow_mut() = layout;
                    if let Some((x, y, pan)) = slide {
                        // Every bed keeps its place on screen, and so does the glide's goal.
                        self.pan_to((pan.0 + x, pan.1 + y));
                        self.target = self.target.map(|to| (to.0 + x, to.1 + y));
                    }
                    self.epoch = Some(epoch);
                    GardenLoad::Loaded(Rc::new(garden))
                }
                Err(error) => {
                    self.layout.borrow_mut().rem = None;
                    self.epoch = None;
                    GardenLoad::Error(error)
                }
            };
    }

    /// This view as a torn-off window takes it: the loaded world, pan, zoom and
    /// selection travel with it, and only what belongs to the old window's pointer and
    /// frame loop starts over.
    pub(super) fn carried(mut self) -> Self {
        self.hover = None;
        self.drag = None;
        self.bed_drag = None;
        self.wind_loop = motion::Ambient::default();
        self
    }

    /// The pane's size at the last paint.
    fn viewport(&self) -> Option<(f32, f32)> {
        self.bounds
            .borrow()
            .map(|bounds| (f32::from(bounds.size.width), f32::from(bounds.size.height)))
    }

    /// Where the world's origin sits in the pane now.
    fn pan(&self) -> (f32, f32) {
        self.clamped(self.pan)
    }

    fn clamped(&self, pan: Option<(f32, f32)>) -> (f32, f32) {
        let layout = self.layout.borrow();
        let world = (layout.width, layout.height);
        clamp_pan(pan, world, self.viewport().unwrap_or(world))
    }

    /// Where the pan is heading: the target while one is set, else the pan.
    fn heading(&self) -> (f32, f32) {
        self.target.unwrap_or_else(|| self.pan())
    }

    fn aim(&mut self, to: (f32, f32)) {
        self.target = Some(self.clamped(Some(to)));
    }

    fn pan_to(&mut self, pan: (f32, f32)) {
        self.pan = Some(pan);
        self.pan = Some(self.pan());
    }

    fn garden_mut(&mut self) -> Option<&mut Garden> {
        match &mut self.state {
            GardenLoad::Loaded(garden) => Some(Rc::make_mut(garden)),
            _ => None,
        }
    }

    fn bed_folder(&self, bed: usize) -> Option<&str> {
        match &self.state {
            GardenLoad::Loaded(garden) => garden.beds.get(bed).map(|bed| bed.folder.as_str()),
            _ => None,
        }
    }

    fn set_blocked(&mut self, cell: Option<Cell>) {
        if let Some(drag) = &mut self.bed_drag {
            drag.blocked = cell;
        }
    }

    /// Lay the world out again, keeping `frozen`'s shift while a bed is carried.
    fn relayout(&mut self, rem: f32, frozen: Option<(f32, f32)>) {
        if let GardenLoad::Loaded(garden) = &self.state {
            *self.layout.borrow_mut() = Layout::compute(garden, rem, frozen);
        }
    }

    /// Put a bed in hand back where it was picked up.
    fn cancel_carry(&mut self) {
        let Some(drag) = self.bed_drag.take() else {
            return;
        };
        let rem = self.layout.borrow().rem.map(f32::from_bits);
        let frozen = Some(self.layout.borrow().shift);
        if let Some(garden) = self.garden_mut() {
            garden.positions = drag.before;
        }
        if let Some(rem) = rem {
            self.relayout(rem, frozen);
        }
    }

    /// A window position in world pixels, before the world's pan.
    fn world_at(&self, position: Point<Pixels>) -> Option<(f32, f32)> {
        let bounds = (*self.bounds.borrow())?;
        let (pan_x, pan_y) = self.pan();
        Some((
            f32::from(position.x - bounds.origin.x) - pan_x,
            f32::from(position.y - bounds.origin.y) - pan_y,
        ))
    }

    /// The plant under a window position.
    fn hit_at(&self, position: Point<Pixels>, rem: f32) -> Option<usize> {
        let bounds = (*self.bounds.borrow())?;
        let (pan_x, pan_y) = self.pan();
        let x = f32::from(position.x - bounds.origin.x) - pan_x;
        let y = f32::from(position.y - bounds.origin.y) - pan_y;
        self.layout.borrow().hit(x, y, rem)
    }
}

/// Reads for the shell tests, which cannot see the layout.
#[cfg(test)]
impl GardenView {
    /// Whether the world was laid out by the load, before any frame asked for it.
    pub(super) fn laid_out(&self) -> bool {
        self.layout.borrow().rem.is_some()
    }

    /// Every bed's cell, in bed order.
    pub(super) fn cells(&self) -> Vec<Cell> {
        self.layout
            .borrow()
            .plots
            .iter()
            .map(|plot| plot.cell)
            .collect()
    }

    /// The cell a bed in hand was refused.
    pub(super) fn refused(&self) -> Option<Cell> {
        self.bed_drag.as_ref().and_then(|drag| drag.blocked)
    }

    /// Whether any two beds' rooms touch.
    pub(super) fn crowded(&self) -> bool {
        let layout = self.layout.borrow();
        (0..layout.plots.len()).any(|bed| !layout.fits(bed, layout.plots[bed].cell))
    }

    /// A window position over the middle of a bed's slab.
    pub(super) fn bed_point(&self, bed: usize, rem: f32) -> Option<Point<Pixels>> {
        let bounds = (*self.bounds.borrow())?;
        let (pan_x, pan_y) = self.pan();
        let layout = self.layout.borrow();
        let plot = layout.plots.get(bed)?;
        let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
        let (cols, rows) = (plot.cols as f32, plot.rows as f32);
        let (x, y) = plot.at(cols / 2., rows / 2., dx, dy);
        Some(point(
            bounds.origin.x + px(x + pan_x),
            bounds.origin.y + px(y + pan_y),
        ))
    }
}

/// The bed's name and count, centred in the label's box, offset by the pan.
fn bed_label_element(
    label: &BedLabel,
    pan: (f32, f32),
    rem: f32,
    name: Hsla,
    count: Hsla,
) -> AnyElement {
    div()
        .absolute()
        .left(px(label.x + pan.0))
        .top(px(label.y + pan.1))
        .w(px(label.width))
        .h(px(rem * scale::X6))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(rem * scale::X2))
        .text_xs()
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(name.opacity(0.85))
                .child(label.name.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_color(count)
                .child(label.count.to_string()),
        )
        .into_any_element()
}

fn folder_label(folder: &str) -> String {
    if folder.is_empty() {
        "Vault root".to_owned()
    } else {
        folder.to_owned()
    }
}

/// The status bar is one line: cap the name so the facts after it survive a narrow
/// window, without hiding a title that fits a wide one.
fn status_title(title: &str, window: &Window) -> String {
    cap_title(title, status_title_max(window))
}

fn cap_title(title: &str, max: usize) -> String {
    if title.chars().count() <= max {
        return title.to_owned();
    }
    let mut capped: String = title.chars().take(max).collect();
    capped.push('…');
    capped
}

fn status_title_max(window: &Window) -> usize {
    cap_for_bar(
        f32::from(window.viewport_size().width),
        f32::from(window.rem_size()),
    )
}

/// The two facts, their cells and the zoom cell reserve about 17rem; at 12px a
/// Latin character runs under 0.4rem, so 0.45rem leaves a margin.
///
/// shortcut: the cap counts characters, so a wide (CJK) title can still crowd the
/// bar, upgrade when a width-aware measure is available.
fn cap_for_bar(width: f32, rem: f32) -> usize {
    let available = width - rem * 17.;
    ((available / (rem * 0.45)) as usize).clamp(16, 140)
}

fn edited_label(mtime_ns: i64) -> String {
    jiff::Timestamp::from_nanosecond(mtime_ns as i128)
        .ok()
        .map(|time| {
            // Day-first, like the project rows' `edited` fact.
            format!(
                "edited {}",
                time.to_zoned_datetime(jiff::tz::TimeZone::system())
                    .strftime("%-d %b")
            )
        })
        .unwrap_or_else(|| "edited unknown".to_owned())
}

fn paint(
    layout: &Layout,
    garden: &Garden,
    colors: PlantColors,
    marks: Marks,
    origin: Point<Pixels>,
    view: Rect,
    window: &mut Window,
) {
    let Marks {
        selected,
        arrange,
        wind,
    } = marks;
    // The rem the layout was made for, so a zoomed world paints at its own scale.
    let rem = layout
        .rem
        .map_or_else(|| f32::from(window.rem_size()), f32::from_bits);
    let ox = f32::from(origin.x);
    let oy = f32::from(origin.y);
    let now = app_core::fs::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as i64);

    let dx = rem * scale::ISO_DX;
    let dy = rem * scale::ISO_DY;
    let skirt = rem * scale::X2;
    let p = |x: f32, y: f32| point(px(x + ox), px(y + oy));

    let day = colors.day;
    // The ground under everything, so the whole pane takes the hour and not just the
    // marks on it. Off, the theme's own fill shows and nothing is painted.
    if day.is_on() {
        let pane = Bounds::from_corners(p(view[0], view[1]), p(view[2], view[3]));
        window.paint_quad(gpui_kit::fill(pane, colors.background));
    }

    if let Some(arrange) = arrange {
        paint_arrange(layout, arrange, colors, rem, &p, &view, window);
    }

    // The wood first: it never touches a bed, so the beds need not sort with it.
    let mut wood = Wood::new();
    for (i, tree) in layout.trees.iter().enumerate() {
        let (x, y, r) = (tree.x, tree.y, tree.r);
        if overlaps(&[x - r * 1.3, y - r * 3., x + r * 1.3, y + r * 0.5], &view) {
            // Trees are heavy: they lean with the gusts and do not flutter.
            wood.add(tree, i as u64, rem, &day, wind.lean(x, y, rem), &p);
        }
    }
    wood.paint(colors, window);

    let mut shadows = Shadows::new();
    let mut soil = Soil::new();
    for plot in &layout.plots {
        // The slab with its pushed corners, skirt and grass, plus a rem of margin.
        let reach = [
            plot.top_x - plot.rows as f32 * dx - dx * 0.3 - rem,
            plot.top_y - dy * 0.4 - rem,
            plot.top_x + plot.cols as f32 * dx + dx * 0.3 + rem,
            plot.top_y + (plot.cols + plot.rows) as f32 * dy + dy * 0.5 + skirt + rem,
        ];
        if overlaps(&reach, &view) {
            soil.add(
                plot,
                rem,
                &day,
                &mut shadows,
                wind.lean(plot.top_x, plot.top_y, rem),
                &p,
            );
        }
    }
    soil.paint(colors, window);

    if let Some(selected) = selected
        && let Some(spot) = layout.spot(selected)
    {
        let mut roots = PathBuilder::stroke(px(scale::HAIRLINE_PX));
        for &neighbour in &garden.adjacency[selected] {
            let Some(other) = layout.spot(neighbour) else {
                continue;
            };
            roots.move_to(p(spot.x, spot.base));
            if other.plot == spot.plot {
                // Hug the slab: along the row to the other's column, then along it.
                let corner = (
                    other.x + (other.row as f32 - spot.row as f32) * dx,
                    other.base + (spot.row as f32 - other.row as f32) * dy,
                );
                roots.line_to(p(corner.0, corner.1));
            }
            roots.line_to(p(other.x, other.base));
        }
        if let Ok(path) = roots.build() {
            window.paint_path(path, colors.accent.opacity(0.45));
        }
    }

    let mut connected = vec![false; garden.plants.len()];
    if let Some(selected) = selected {
        for &neighbour in &garden.adjacency[selected] {
            connected[neighbour] = true;
        }
    }
    let mut plants = Plants::new();
    for &position in &layout.paint_order {
        let spot = &layout.spots[position];
        // Room for the lean, leaves and a bloom around the stem.
        if !overlaps(
            &[
                spot.x - rem * 2.,
                spot.top - rem,
                spot.x + rem * 2.,
                spot.base + dy,
            ],
            &view,
        ) {
            continue;
        }
        let plant = &garden.plants[spot.index];
        let is_selected = selected == Some(spot.index);
        let dimmed = selected.is_some() && !is_selected && !connected[spot.index];
        let stand = Stand {
            x: spot.x,
            base: spot.base,
            top: spot.top,
            lean: (jitter(plant.seed, 0) - 0.5) * rem * 0.5,
            seed: plant.seed,
            kind: plant.kind,
            in_refs: plant.in_refs,
            bucket: age_bucket(plant, now) * 2 + dimmed as usize,
            selected: is_selected,
            sway: wind.sway(spot.x, spot.base, rem, plant.seed),
        };
        shadows.plant(&stand, rem, &day, &p);
        plants.add(&stand, rem, &p);
    }
    shadows.paint(colors, window);
    plants.paint(colors, selected.is_some(), window);

    // The selected tile outlined in accent: one marker, iso-native.
    if let Some(selected) = selected
        && let Some(spot) = layout.spot(selected)
    {
        let mut marker = PathBuilder::stroke(px(scale::HAIRLINE_PX));
        let corners = layout.plots[spot.plot].cell_corners(spot.col, spot.row, dx, dy);
        marker.move_to(p(corners[0].0, corners[0].1));
        for (x, y) in corners[1..].iter().copied() {
            marker.line_to(p(x, y));
        }
        marker.line_to(p(corners[0].0, corners[0].1));
        if let Ok(path) = marker.build() {
            window.paint_path(path, colors.accent);
        }
    }
}

/// What is pointed at and what is being moved, on top of the world itself.
#[derive(Default)]
struct Marks<'a> {
    selected: Option<usize>,
    arrange: Option<&'a Arrange>,
    /// The wind the world stands in.
    wind: Wind,
}

/// What arrange mode adds to the painted world.
struct Arrange {
    danger: Hsla,
    /// The bed in hand: its footprint is tinted where it stands.
    held: Option<usize>,
    /// The bed in hand and the cell it was refused.
    refused: Option<(usize, Cell)>,
}

/// The tile grid under the beds, and the slab of a bed in hand, tinted where it
/// stands or where it was refused. Only the lines the pane can see are built, in
/// one stroke.
fn paint_arrange(
    layout: &Layout,
    arrange: &Arrange,
    colors: PlantColors,
    rem: f32,
    p: &impl Fn(f32, f32) -> Point<Pixels>,
    view: &Rect,
    window: &mut Window,
) {
    let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
    // A tile corner in the world.
    let at = |u: f32, v: f32| (layout.shift.0 + (u - v) * dx, layout.shift.1 + (u + v) * dy);
    let corners = [
        layout.tiles(view[0], view[1], dx, dy),
        layout.tiles(view[2], view[1], dx, dy),
        layout.tiles(view[0], view[3], dx, dy),
        layout.tiles(view[2], view[3], dx, dy),
    ];
    let span = |pick: fn(&(f32, f32)) -> f32| {
        let lo = corners.iter().map(pick).fold(f32::MAX, f32::min).floor();
        let hi = corners.iter().map(pick).fold(f32::MIN, f32::max).ceil();
        (lo, hi)
    };
    let ((u0, u1), (v0, v1)) = (span(|c| c.0), span(|c| c.1));
    // shortcut: no grid when zoomed so far out that its lines would be a haze,
    // upgrade if the zoom range ever allows that.
    if (u1 - u0) + (v1 - v0) <= 600. {
        let mut grid = PathBuilder::stroke(px(scale::HAIRLINE_PX));
        let mut u = u0;
        while u <= u1 {
            let (from, to) = (at(u, v0), at(u, v1));
            grid.move_to(p(from.0, from.1));
            grid.line_to(p(to.0, to.1));
            u += 1.;
        }
        let mut v = v0;
        while v <= v1 {
            let (from, to) = (at(u0, v), at(u1, v));
            grid.move_to(p(from.0, from.1));
            grid.line_to(p(to.0, to.1));
            v += 1.;
        }
        if let Ok(path) = grid.build() {
            window.paint_path(path, colors.border.opacity(0.6));
        }
    }
    let mut footprint = |plot: usize, cell: Cell, color: Hsla| {
        let Some(plot) = layout.plots.get(plot) else {
            return;
        };
        let (u, v) = (cell.0 as f32, cell.1 as f32);
        let (cols, rows) = (plot.cols as f32, plot.rows as f32);
        let ring: Vec<_> = [(u, v), (u + cols, v), (u + cols, v + rows), (u, v + rows)]
            .iter()
            .map(|&(u, v)| {
                let (x, y) = at(u, v);
                p(x, y)
            })
            .collect();
        let mut fill = PathBuilder::fill();
        fill.add_polygon(&ring, true);
        if let Ok(path) = fill.build() {
            window.paint_path(path, color.opacity(0.16));
        }
        let mut edge = PathBuilder::stroke(px(scale::HAIRLINE_PX));
        edge.add_polygon(&ring, true);
        if let Ok(path) = edge.build() {
            window.paint_path(path, color);
        }
    };
    if let Some(held) = arrange.held
        && let Some(plot) = layout.plots.get(held)
    {
        footprint(held, plot.cell, colors.accent);
    }
    if let Some((held, cell)) = arrange.refused {
        footprint(held, cell, arrange.danger);
    }
}

/// A read-only Garden miniature for the welcome stage: the real model, layout
/// and painter over a fixed demo vault, with no hover, pan or vault access.
pub(super) struct GardenPreview {
    garden: Rc<Garden>,
}

impl GardenPreview {
    pub(super) fn demo() -> Self {
        let now = app_core::fs::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos() as i64);
        let mut notes = Vec::new();
        let mut add = |path: &str, size: u64| {
            let title = path
                .rsplit_once('/')
                .map_or(path, |(_, name)| name)
                .strip_suffix(".md")
                .unwrap_or(path)
                .to_owned();
            notes.push(app_core::index::NoteSummary {
                path: path.to_owned(),
                title,
                size,
                mtime_ns: now,
                created: None,
            });
        };
        add("Uni/Week 3.md", 1_800);
        add("Uni/Reading list.md", 900);
        add("Uni/Outline the parser.md", 3_600);
        add("Uni/Lecture 04.md", 520);
        add("Reading/Notes.md", 1_300);
        add("Reading/Chapter 4.md", 700);
        let edge = |source: &str, target: &str| app_core::index::LinkEdge {
            source: source.to_owned(),
            target: Some(target.to_owned()),
        };
        let edges = vec![
            edge("Uni/Week 3.md", "Uni/Reading list.md"),
            edge("Uni/Outline the parser.md", "Uni/Reading list.md"),
            edge("Uni/Lecture 04.md", "Uni/Reading list.md"),
            edge("Uni/Reading list.md", "Uni/Week 3.md"),
        ];
        let mut garden = Garden::build(notes, edges);
        // Side by side, on cells that keep the miniature inside its stage.
        garden.positions =
            BTreeMap::from([("Reading".to_owned(), (0, 0)), ("Uni".to_owned(), (3, -3))]);
        Self {
            garden: Rc::new(garden),
        }
    }

    /// Paint the miniature centred in the stage. Bed labels use the same pan as
    /// the canvas, so they stay glued to their plots.
    // shortcut: the seven-note demo layout is rebuilt each frame; upgrade if the
    // preview ever grows past a fixed miniature.
    pub(super) fn render(
        &self,
        rem: f32,
        viewport: (f32, f32),
        colors: PlantColors,
        foreground: Hsla,
        muted: Hsla,
    ) -> AnyElement {
        let layout = Layout::compute(&self.garden, rem, None);
        let bounds = preview_bounds(&layout, rem);
        let width = (bounds[2] - bounds[0]).max(1.);
        let height = (bounds[3] - bounds[1]).max(1.);
        let pan = (
            (viewport.0 - width) / 2. - bounds[0],
            (viewport.1 - height) / 2. - bounds[1],
        );
        let labels: Vec<AnyElement> = layout
            .labels
            .iter()
            .map(|label| bed_label_element(label, pan, rem, foreground, muted))
            .collect();
        let layout = Rc::new(layout);
        let paint_layout = layout.clone();
        let paint_garden = self.garden.clone();
        let plants = self.garden.plants.len();
        div()
            .id("welcome-garden")
            .test_support()
            .aria_label(format!("Garden - {plants} plants"))
            .relative()
            .size_full()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let origin =
                            point(bounds.origin.x + px(pan.0), bounds.origin.y + px(pan.1));
                        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                        paint(
                            &paint_layout,
                            &paint_garden,
                            colors,
                            Marks::default(),
                            origin,
                            [-pan.0, -pan.1, -pan.0 + w, -pan.1 + h],
                            window,
                        );
                    },
                )
                .absolute()
                .size_full(),
            )
            .children(labels)
            .into_any_element()
    }
}

/// Everything the preview paints, without the world's empty outer padding.
fn preview_bounds(layout: &Layout, rem: f32) -> Rect {
    let dx = rem * scale::ISO_DX;
    let dy = rem * scale::ISO_DY;
    let skirt = rem * scale::X2;
    let bed_label = rem * scale::X6;
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let include = |bounds: &mut Rect, x0: f32, y0: f32, x1: f32, y1: f32| {
        bounds[0] = bounds[0].min(x0);
        bounds[1] = bounds[1].min(y0);
        bounds[2] = bounds[2].max(x1);
        bounds[3] = bounds[3].max(y1);
    };
    for plot in &layout.plots {
        let corners = plot.corners(dx, dy);
        let min_x = corners
            .iter()
            .map(|corner| corner.0)
            .fold(f32::MAX, f32::min);
        let max_x = corners
            .iter()
            .map(|corner| corner.0)
            .fold(f32::MIN, f32::max);
        let min_y = corners
            .iter()
            .map(|corner| corner.1)
            .fold(f32::MAX, f32::min);
        let max_y = corners
            .iter()
            .map(|corner| corner.1)
            .fold(f32::MIN, f32::max);
        include(&mut bounds, min_x, min_y, max_x, max_y + skirt);
    }
    for label in &layout.labels {
        include(
            &mut bounds,
            label.x,
            label.y,
            label.x + label.width,
            label.y + bed_label,
        );
    }
    for tree in &layout.trees {
        include(
            &mut bounds,
            tree.x - tree.r,
            tree.y - tree.r * 2.9,
            tree.x + tree.r,
            tree.y + tree.r * 0.4,
        );
    }
    for spot in &layout.spots {
        let side = rem * scale::X3;
        include(
            &mut bounds,
            spot.x - side,
            spot.top - side,
            spot.x + side,
            spot.base + side,
        );
    }
    bounds
}

/// Age quantized to 8 steps between fresh (0) and 30 days stale (7), for paint
/// batching. Older notes stay at 7: they must not wrap round to fresh.
fn age_bucket(plant: &Plant, now: i64) -> usize {
    let age = (now - plant.mtime_ns).max(0) as f32 / (30. * 86_400. * 1e9);
    ((age * 7.).round() as usize).min(7)
}

fn bucket_color(bucket: usize, colors: PlantColors) -> Hsla {
    fade(
        (bucket / 2) as f32 / 7.,
        colors,
        if bucket % 2 == 1 { 0.35 } else { 1. },
    )
}

/// Keep the green hue and only desaturate: mixing hue toward the blue-gray
/// muted foreground passes through teal at mid-age.
fn fade(t: f32, colors: PlantColors, alpha: f32) -> Hsla {
    fade_from(colors.green, t, colors, alpha)
}

/// `base` as it ages (`t` 0 fresh, 1 a month stale): its own hue, moving to the gray's
/// saturation and lightness, so a wilted rose and a wilted sunflower are both gray.
fn fade_from(base: Hsla, t: f32, colors: PlantColors, alpha: f32) -> Hsla {
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Hsla {
        h: base.h,
        s: mix(base.s, colors.gray.s),
        l: mix(base.l, colors.gray.l),
        a: alpha,
    }
}

/// The batch a head joins: its kind, then four steps of age (a head is a few pixels,
/// so eight would show nothing more), then dimmed or not. `bucket` is the plant's
/// age bucket times two, plus one when dimmed.
fn head_key(kind: Kind, bucket: usize) -> usize {
    kind as usize * 8 + (bucket / 4) * 2 + bucket % 2
}

/// The colour of a [`head_key`]'s batch: the kind's flower fading to the muted gray.
fn head_color(key: usize, colors: PlantColors) -> Hsla {
    let (kind, step, dimmed) = (key / 8, (key % 8) / 2, key % 2 == 1);
    fade_from(
        colors.bloom[kind],
        step as f32 / 3.,
        colors,
        if dimmed { 0.35 } else { 1. },
    )
}

/// A closed polygon by path commands. `PathBuilder::add_polygon` collects its points
/// into a fresh `Vec` on every call, and a frame paints thousands of blobs, leaves,
/// trunks and faces.
fn polygon(path: &mut PathBuilder, points: &[Point<Pixels>]) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    path.move_to(*first);
    for &point in rest {
        path.line_to(point);
    }
    path.close();
}

/// A steady wind of some level in place of the clock's for as long as the guard lives:
/// tests see dead air otherwise, so none depends on the date.
#[cfg(test)]
pub(super) struct TestWind;

#[cfg(test)]
impl TestWind {
    pub(super) fn blow(level: f32) -> Self {
        wind::CLOCK.with(|clock| clock.set(Wind::steady(level)));
        Self
    }
}

#[cfg(test)]
impl Drop for TestWind {
    fn drop(&mut self) {
        wind::CLOCK.with(|clock| clock.set(Wind::still()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::index::{LinkEdge, NoteSummary};

    fn note(path: &str) -> NoteSummary {
        NoteSummary {
            path: path.to_owned(),
            title: path.to_owned(),
            size: 100,
            mtime_ns: 0,
            created: None,
        }
    }

    fn edge(source: &str, target: Option<&str>) -> LinkEdge {
        LinkEdge {
            source: source.to_owned(),
            target: target.map(str::to_owned),
        }
    }

    /// Where a Garden load spends its time, phase by phase, on a 5,000-note vault in 100
    /// folders. Measurement, not a gate:
    /// `cargo test -p app-ui --lib garden_load_phases -- --ignored --nocapture`.
    #[test]
    #[ignore = "measurement"]
    fn garden_load_phases() {
        use std::time::Instant;
        let temp = tempfile::tempdir().expect("vault");
        let state = tempfile::tempdir().expect("state");
        let n = 5000;
        for i in 0..n {
            let path = temp.path().join(format!("f{}/n{i}.md", i % 100));
            app_core::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
            app_core::fs::write(
                path,
                format!(
                    "# n{i}\n\n[[n{}]] [[n{}]]\n{}",
                    (i * 7 + 1) % n,
                    (i * 13 + 5) % n,
                    "x".repeat(i % 3000)
                ),
            )
            .expect("note");
        }
        let vault = Vault::open(temp.path()).expect("vault");
        let index_path = state.path().join("index.db");
        let time = |what: &str, mut run: Box<dyn FnMut() + '_>| {
            let mut times = Vec::new();
            for _ in 0..5 {
                let t = Instant::now();
                run();
                times.push(t.elapsed());
            }
            times.sort();
            println!(
                "{what}: median {:?} (min {:?}, max {:?})",
                times[2], times[0], times[4]
            );
        };
        let t = Instant::now();
        let mut index = Index::open(&index_path).expect("open");
        index.rescan(&vault).expect("cold rescan");
        println!("cold open + rescan (builds the index): {:?}", t.elapsed());
        drop(index);
        time(
            "Index::open (existing file)",
            Box::new(|| {
                std::hint::black_box(Index::open(&index_path).expect("open"));
            }),
        );
        let mut index = Index::open(&index_path).expect("open");
        time(
            "vault.list_notes (the walk)",
            Box::new(|| {
                std::hint::black_box(vault.list_notes().expect("list"));
            }),
        );
        time(
            "index.rescan, nothing changed",
            Box::new(|| {
                index.rescan(&vault).expect("rescan");
            }),
        );
        let notes = index.note_summaries().expect("summaries");
        let edges = index.link_edges().expect("edges");
        time(
            "note_summaries",
            Box::new(|| {
                std::hint::black_box(index.note_summaries().expect("summaries"));
            }),
        );
        time(
            "link_edges",
            Box::new(|| {
                std::hint::black_box(index.link_edges().expect("edges"));
            }),
        );
        time(
            "Garden::build",
            Box::new(|| {
                std::hint::black_box(Garden::build(notes.clone(), edges.clone()));
            }),
        );
        let t = Instant::now();
        let positions = app_runtime::garden::load(vault.root());
        println!(
            "positions load: {:?} ({} saved)",
            t.elapsed(),
            positions.len()
        );
        let garden = Garden::build(notes, edges);
        time(
            "Layout::compute (rem 14)",
            Box::new(|| {
                std::hint::black_box(Layout::compute(&garden, 14., None));
            }),
        );
        let base = Layout::compute(&garden, 14., None);
        time(
            "Layout::rescaled (one zoom step, cells kept)",
            Box::new(|| {
                std::hint::black_box(base.rescaled(&garden, 17.5));
            }),
        );
    }

    /// The plain search `place` replaced: the same three steps, but every bed walks every
    /// cell from its start and tests it against every placed bed. Kept to prove the fast
    /// one picks the same cells.
    fn place_reference(
        garden: &Garden,
        sizes: &[(usize, usize)],
        reach: &[Rect],
        dx: f32,
        dy: f32,
    ) -> Vec<Cell> {
        let mut rooms: Vec<Rect> = Vec::new();
        let mut held: Vec<[i32; 4]> = Vec::new();
        let mut cells = vec![(0, 0); garden.beds.len()];
        let (mut saved, unsaved): (Vec<usize>, Vec<usize>) = (0..garden.beds.len())
            .partition(|&bed| garden.positions.contains_key(&garden.beds[bed].folder));
        saved.sort_by_key(|&bed| (std::cmp::Reverse(claim_area(sizes[bed])), bed));
        let given = |bed: usize| garden.positions[&garden.beds[bed].folder];
        let mut set_aside = Vec::new();
        for bed in saved {
            let mine = claim(given(bed), sizes[bed]);
            if held.iter().all(|other| clear(&mine, other)) {
                rooms.push(reach_at(&reach[bed], given(bed), dx, dy));
                held.push(mine);
                cells[bed] = given(bed);
            } else {
                set_aside.push(bed);
            }
        }
        let mut walk = |bed: usize, start: Cell, given: bool, held: &mut Vec<[i32; 4]>| {
            let cell = (0..)
                .flat_map(band)
                .map(|(a, b)| (start.0 + a, start.1 + b))
                .find(|&cell| {
                    let mine = claim(cell, sizes[bed]);
                    held.iter().all(|other| clear(&mine, other))
                        && (given
                            || !rooms
                                .iter()
                                .any(|other| overlaps(other, &reach_at(&reach[bed], cell, dx, dy))))
                })
                .unwrap_or(start);
            rooms.push(reach_at(&reach[bed], cell, dx, dy));
            held.push(claim(cell, sizes[bed]));
            cells[bed] = cell;
        };
        for bed in set_aside {
            walk(bed, given(bed), true, &mut held);
        }
        for bed in unsaved {
            walk(bed, (0, 0), false, &mut held);
        }
        cells
    }

    /// A random garden for placement tests: folders of every size, a third of them saved
    /// (some onto each other); the small ones crowd the frontier, where a wrongly skipped
    /// cell would show.
    #[allow(clippy::type_complexity)]
    fn random_garden(round: u64) -> (Garden, Vec<(usize, usize)>, Vec<Rect>, f32, f32) {
        let (dx, dy) = (14. * scale::ISO_DX, 14. * scale::ISO_DY);
        let beds = 3 + (round as usize * 7) % 70;
        let notes: Vec<_> = (0..beds)
            .flat_map(|bed| {
                let most = if round.is_multiple_of(2) { 30. } else { 6. };
                let count = 1 + (jitter(round, bed as u32) * most) as usize;
                (0..count).map(move |n| note(&format!("f{bed:02}/n{n}.md")))
            })
            .collect();
        let mut garden = Garden::build(notes, Vec::new());
        for (index, bed) in garden.beds.iter().enumerate() {
            if jitter(round + 100, index as u32) < 0.33 {
                let cell =
                    |lane: u32| (jitter(round + 200, index as u32 * 2 + lane) * 12.) as i32 - 6;
                garden
                    .positions
                    .insert(bed.folder.clone(), (cell(0), cell(1)));
            }
        }
        let mut sizes = Vec::new();
        let mut reach = Vec::new();
        for (index, bed) in garden.beds.iter().enumerate() {
            let (cols, rows) = bed_size(bed.len);
            sizes.push((cols, rows));
            let wide = (cols + rows) as f32 * dx;
            let tall = (cols + rows) as f32 * dy + jitter(round + 300, index as u32) * 6. * dy;
            reach.push([-wide * 0.6, -tall * 0.4, wide * 0.6, tall * 0.9]);
        }
        (garden, sizes, reach, dx, dy)
    }

    #[test]
    fn the_fast_placement_picks_the_cells_the_plain_search_does() {
        for round in 0..30 {
            let (garden, sizes, reach, dx, dy) = random_garden(round);
            assert_eq!(
                place(&garden, &sizes, &reach, dx, dy),
                place_reference(&garden, &sizes, &reach, dx, dy),
                "round {round}, {} beds",
                garden.beds.len()
            );
        }
    }

    #[test]
    fn placement_leaves_no_two_beds_overlapping_and_moves_only_beds_that_clash() {
        for round in 0..30 {
            let (garden, sizes, reach, dx, dy) = random_garden(round);
            let cells = place(&garden, &sizes, &reach, dx, dy);
            let claims: Vec<_> = cells
                .iter()
                .zip(&sizes)
                .map(|(&cell, &size)| claim(cell, size))
                .collect();
            for (a, b) in (0..claims.len()).flat_map(|a| (0..a).map(move |b| (a, b))) {
                assert!(
                    clear(&claims[a], &claims[b]),
                    "round {round}: beds {a} and {b} overlap"
                );
            }
            // A saved bed whose cells nobody else was given stays exactly where it was put.
            let given: Vec<Option<Cell>> = garden
                .beds
                .iter()
                .map(|bed| garden.positions.get(&bed.folder).copied())
                .collect();
            for (bed, cell) in given.iter().enumerate() {
                let Some(cell) = *cell else { continue };
                let mine = claim(cell, sizes[bed]);
                let alone = given.iter().enumerate().all(|(other, cell)| {
                    other == bed || cell.is_none_or(|cell| clear(&mine, &claim(cell, sizes[other])))
                });
                if alone {
                    assert_eq!(
                        cells[bed], cell,
                        "round {round}: bed {bed} moved with no one in its way"
                    );
                }
            }
        }
    }

    #[test]
    fn of_two_saved_beds_on_one_spot_the_bigger_stays_whatever_the_listing_order() {
        // `a` sorts first but is one note; `z` is nine. Both were put on the same cell.
        let mut notes = vec![note("a/n.md")];
        notes.extend((0..9).map(|k| note(&format!("z/n{k}.md"))));
        let mut garden = Garden::build(notes, Vec::new());
        garden.positions = BTreeMap::from([("a".to_owned(), (2, 2)), ("z".to_owned(), (2, 2))]);
        let layout = Layout::compute(&garden, 16., None);
        let cells = cells_of(&garden, &layout);
        assert_eq!(cells["z"], (2, 2), "the big bed keeps its cell");
        assert_ne!(cells["a"], (2, 2), "the small one gives way");
        assert!(layout.fits(0, cells["a"]) && layout.fits(1, cells["z"]));
    }

    #[test]
    fn leaves_count_distinct_incoming_links_and_skip_self_and_broken_ones() {
        let garden = Garden::build(
            vec![note("a.md"), note("b.md"), note("c.md")],
            vec![
                edge("a.md", Some("b.md")),
                edge("a.md", Some("b.md")),
                edge("b.md", Some("b.md")),
                edge("c.md", Some("missing.md")),
                edge("c.md", None),
            ],
        );
        let leaves = |path: &str| {
            garden
                .plants
                .iter()
                .find(|plant| plant.path == path)
                .map_or(0, |plant| plant.in_refs)
        };
        assert_eq!(leaves("b.md"), 1);
        assert_eq!(leaves("a.md"), 0);
        assert_eq!(leaves("c.md"), 0);
        // Roots use display order too: a and b are each other's only neighbour.
        let index = |path: &str| {
            garden
                .plants
                .iter()
                .position(|plant| plant.path == path)
                .expect("plant")
        };
        assert_eq!(garden.adjacency[index("a.md")], [index("b.md")]);
        assert_eq!(garden.adjacency[index("b.md")], [index("a.md")]);
    }

    #[test]
    fn arrows_move_to_the_nearest_plant_on_screen() {
        let garden = Garden::build(
            (0..5).map(|index| note(&format!("n{index}.md"))).collect(),
            Vec::new(),
        );
        let layout = Layout::compute(&garden, 16., None);
        assert_eq!(layout.labels[0].name, "Vault root");
        assert_eq!(layout.labels[0].count, 5);
        assert_eq!(layout.plots.len(), 1);
        assert_eq!((layout.plots[0].cols, layout.plots[0].rows), (3, 2));
        // Reading order is row-major in plot coordinates.
        let at = |index: usize| {
            let spot = layout.spot(index).expect("spot");
            (spot.col, spot.row)
        };
        assert_eq!(at(0), (0, 0));
        assert_eq!(at(3), (0, 1));
        assert_eq!(at(4), (1, 1));
        assert_eq!(layout.step(None, "down", 5), Some(0));
        assert_eq!(layout.step(None, "up", 5), Some(4));
        // Right follows +col; Down takes the plant straight below on screen,
        // which from the corner is the (1, 1) diagonal.
        assert_eq!(layout.step(Some(0), "right", 5), Some(1));
        assert_eq!(layout.step(Some(0), "down", 5), Some(4));
        assert_eq!(layout.step(Some(1), "right", 5), Some(2));
        assert_eq!(layout.step(Some(1), "left", 5), Some(0));
        // Nothing sits below the right corner on screen: (1, 1) is level with it.
        assert_eq!(layout.step(Some(2), "down", 5), Some(2));
        assert_eq!(layout.step(Some(4), "up", 5), Some(0));
        assert_eq!(layout.step(Some(0), "up", 5), Some(0));
        assert_eq!(layout.step(Some(4), "down", 5), Some(4));
    }

    #[test]
    fn beds_trees_and_plants_stay_in_the_world_and_off_each_other() {
        // Several folders of uneven size, so placement has something to pack.
        for count in [0, 1, 12, 100, 1_000] {
            let garden = Garden::build(
                (0..count)
                    .map(|index| note(&format!("f{}/n{index}.md", index % (1 + count / 40))))
                    .collect(),
                Vec::new(),
            );
            for rem in [14., 16., 20.] {
                let layout = Layout::compute(&garden, rem, None);
                assert_eq!(layout.spots.len(), count, "{count} notes at {rem}");
                let dx = rem * scale::ISO_DX;
                let inside = |x: f32, y: f32| {
                    (0. ..=layout.width).contains(&x) && (0. ..=layout.height).contains(&y)
                };
                for spot in &layout.spots {
                    assert!(inside(spot.x, spot.top) && inside(spot.x, spot.base));
                }
                let beds: Vec<Rect> = layout
                    .plots
                    .iter()
                    .zip(&layout.labels)
                    .map(|(plot, label)| {
                        let (cols, rows) = (plot.cols as f32, plot.rows as f32);
                        // The slab and the name hanging under it.
                        [
                            (plot.top_x - rows * dx).min(label.x),
                            plot.top_y,
                            (plot.top_x + cols * dx).max(label.x + label.width),
                            label.y + rem * scale::X6,
                        ]
                    })
                    .collect();
                for (a, first) in beds.iter().enumerate() {
                    assert!(inside(first[0], first[1]) && inside(first[2], first[3]));
                    for second in &beds[a + 1..] {
                        assert!(!overlaps(first, second), "{count} notes: beds overlap");
                    }
                }
                let dy = rem * scale::ISO_DY;
                for tree in &layout.trees {
                    let (x, y, r) = (tree.x, tree.y, tree.r);
                    assert!(inside(x - r, y - r * 2.8) && inside(x + r, y));
                    for plot in &layout.plots {
                        assert!(
                            !plot.covers(x, y, dx, dy, 0.),
                            "{count} notes: a tree on a bed"
                        );
                        // A canopy over a slab is only allowed from behind it.
                        let (u, v) = plot.uv(x, y, dx, dy);
                        assert!(
                            u < 0. || v < 0. || !plot.covers(x, y - r * 2.8, dx, dy, 0.),
                            "{count} notes: a tree in front of a bed"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn each_bed_grows_one_tree_per_three_notes_and_pines_mark_rest() {
        let bed = |folder: &str, count: usize, mtime_ns: i64| {
            (0..count)
                .map(|index| NoteSummary {
                    mtime_ns,
                    ..note(&format!("{folder}/n{index}.md"))
                })
                .collect::<Vec<_>>()
        };
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos() as i64);
        let notes = [
            bed("a", 5, 0),
            bed("b", 12, 0),
            bed("c", 30, now),
            bed("d", 1, now),
        ]
        .concat();
        let garden = Garden::build(notes, Vec::new());
        let layout = Layout::compute(&garden, 16., None);
        // 2 + 4 + 10 + 1 trees (even a lone note's folder has one); the two rested
        // folders grow pines.
        let pines = layout.trees.iter().filter(|tree| tree.pine).count();
        assert_eq!((layout.trees.len(), pines), (17, 6));
        // The grove comes from the folder's hash, so it never shuffles.
        let again = Layout::compute(&garden, 16., None);
        assert!(
            layout
                .trees
                .iter()
                .zip(&again.trees)
                .all(|(a, b)| a.x == b.x && a.y == b.y)
        );
    }

    #[test]
    fn the_pan_centres_a_small_world_and_keeps_a_big_one_on_screen() {
        // Smaller than the pane: centred, whatever was asked.
        assert_eq!(
            clamp_pan(Some((-500., 40.)), (200., 100.), (800., 600.)),
            (300., 250.)
        );
        // Bigger: centred at first, then free until an edge reaches the pane's middle.
        assert_eq!(
            clamp_pan(None, (2000., 1000.), (800., 600.)),
            (-600., -200.)
        );
        assert_eq!(
            clamp_pan(Some((5000., -900.)), (2000., 1000.), (800., 600.)),
            (400., -700.)
        );
        assert_eq!(
            clamp_pan(Some((-5000., 300.)), (2000., 1000.), (800., 600.)),
            (-1600., 300.)
        );
        // An edge bed can sit well clear of the pane edge: the world's right edge
        // may be dragged all the way in past the pane's right side.
        assert!(clamp_pan(Some((-1500., 0.)), (2000., 1000.), (800., 600.)).0 < -1200.);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer_still() {
        // The world point under the anchor is (anchor - pan) / scale; it must not move.
        let (pan, anchor) = ((-120., 40.), (300., 200.));
        let after = zoom_pan(pan, anchor, 1.25);
        let before = ((anchor.0 - pan.0) / 1., (anchor.1 - pan.1) / 1.);
        let now = ((anchor.0 - after.0) / 1.25, (anchor.1 - after.1) / 1.25);
        assert!((before.0 - now.0).abs() < 1e-3 && (before.1 - now.1).abs() < 1e-3);
        assert_eq!(zoom_pan(pan, anchor, 1.), pan);
    }

    #[test]
    fn the_pan_eases_to_its_target_and_lands_on_it() {
        let target = (-100., 40.);
        let (mut pan, mut frames) = ((0., 0.), 0);
        loop {
            let (next, arrived) = follow_step(pan, target, 0.3);
            // Never overshoots, never goes backwards.
            assert!(next.0 <= pan.0 && next.1 >= pan.1);
            pan = next;
            frames += 1;
            if arrived {
                break;
            }
            assert!(frames < 100, "never arrives");
        }
        assert_eq!(pan, target);
        // A long frame covers more of the gap in one step, not a different path.
        assert!(follow_step((0., 0.), target, 0.9).0.0 < follow_step((0., 0.), target, 0.1).0.0);
    }

    #[test]
    fn painter_order_is_back_rows_first() {
        let garden = Garden::build(
            (0..12).map(|index| note(&format!("n{index}.md"))).collect(),
            Vec::new(),
        );
        let layout = Layout::compute(&garden, 16., None);
        let sums: Vec<usize> = layout
            .paint_order
            .iter()
            .map(|&position| {
                let spot = &layout.spots[position];
                spot.plot * 100 + spot.col + spot.row
            })
            .collect();
        assert!(sums.windows(2).all(|pair| pair[0] <= pair[1]), "{sums:?}");
    }

    #[test]
    fn a_plants_tile_and_stem_are_its_target() {
        let garden = Garden::build(vec![note("a.md"), note("b.md")], Vec::new());
        let layout = Layout::compute(&garden, 14., None);
        let (back, front) = (&layout.spots[0], &layout.spots[1]);
        assert_eq!(layout.hit(front.x, front.base, 14.), Some(1));
        // Up the stem, clear of the neighbour's tile.
        assert_eq!(
            layout.hit(back.x, (back.top + back.base) / 2., 14.),
            Some(0)
        );
        assert_eq!(layout.hit(-50., -50., 14.), None);
    }

    #[test]
    fn plants_are_nudged_off_the_grid_but_stay_on_their_bed() {
        let garden = Garden::build(
            (0..20).map(|index| note(&format!("n{index}.md"))).collect(),
            Vec::new(),
        );
        let layout = Layout::compute(&garden, 16., None);
        let (dx, dy) = (16. * scale::ISO_DX, 16. * scale::ISO_DY);
        let nudged = layout
            .spots
            .iter()
            .filter(|spot| (spot.x - spot.cx).abs() > 0.5 || (spot.base - spot.cy).abs() > 0.5)
            .count();
        assert!(
            nudged >= 18,
            "only {nudged} of 20 plants left their cell centre"
        );
        for spot in &layout.spots {
            // A quarter cell each way, so a nudge never reaches the next cell's centre.
            assert!((spot.x - spot.cx).abs() <= dx * 0.5 + 0.01);
            assert!((spot.base - spot.cy).abs() <= dy * 0.5 + 0.01);
        }
        // The same garden lays out the same way.
        let again = Layout::compute(&garden, 16., None);
        assert!(
            layout
                .spots
                .iter()
                .zip(&again.spots)
                .all(|(a, b)| a.x == b.x && a.base == b.base)
        );
    }

    #[test]
    fn jitter_is_stable_and_spread_over_zero_to_one() {
        let samples: Vec<f32> = (0..256).map(|lane| jitter(42, lane)).collect();
        assert!(samples.iter().all(|value| (0. ..1.).contains(value)));
        assert_eq!(jitter(42, 7), jitter(42, 7));
        assert_ne!(jitter(42, 7), jitter(43, 7));
        let mean = samples.iter().sum::<f32>() / 256.;
        assert!((0.4..0.6).contains(&mean), "mean {mean}");
    }

    #[test]
    fn every_bed_stands_exactly_on_the_grid() {
        // Beds of every shape, 1x1 included: slab corners, plant cells and the
        // arrange grid are one lattice, so nothing sits a few pixels off a line.
        let garden = Garden::build(
            [1, 2, 3, 4, 8, 9, 30]
                .iter()
                .flat_map(|&count| {
                    (0..count).map(move |index| note(&format!("f{count}/n{index}.md")))
                })
                .collect(),
            Vec::new(),
        );
        for rem in [14., 16., 21.5] {
            let layout = Layout::compute(&garden, rem, None);
            let (dx, dy) = (rem * scale::ISO_DX, rem * scale::ISO_DY);
            for plot in &layout.plots {
                let (cols, rows) = (plot.cols as i32, plot.rows as i32);
                let on_grid = |(x, y): (f32, f32), u: i32, v: i32| {
                    let want = (
                        layout.shift.0 + (u - v) as f32 * dx,
                        layout.shift.1 + (u + v) as f32 * dy,
                    );
                    (x - want.0).abs() < 1e-3 && (y - want.1).abs() < 1e-3
                };
                let (u, v) = plot.cell;
                let [top, right, bottom, left] = plot.corners(dx, dy);
                assert!(on_grid(top, u, v), "top corner off the grid at {rem}");
                assert!(on_grid(right, u + cols, v), "right corner off the grid");
                assert!(on_grid(bottom, u + cols, v + rows), "bottom off the grid");
                assert!(on_grid(left, u, v + rows), "left corner off the grid");
                // Every plant cell is a whole grid cell inside the slab.
                for (col, row) in [(0, 0), (cols - 1, rows - 1)] {
                    let cell = plot.cell_corners(col as usize, row as usize, dx, dy);
                    assert!(on_grid(cell[0], u + col, v + row));
                    assert!(on_grid(cell[2], u + col + 1, v + row + 1));
                }
            }
        }
    }

    #[test]
    fn saved_cells_are_kept_and_a_clash_moves_to_the_nearest_free_cell() {
        let notes = || {
            ["a", "b", "c"]
                .iter()
                .flat_map(|folder| (0..4).map(move |k| note(&format!("{folder}/n{k}.md"))))
                .collect::<Vec<_>>()
        };
        let mut garden = Garden::build(notes(), Vec::new());
        garden.positions = BTreeMap::from([
            ("a".to_owned(), (0, 0)),
            ("b".to_owned(), (9, -9)),
            // On top of `a`: it must give way, not overlap.
            ("c".to_owned(), (0, 0)),
        ]);
        let layout = Layout::compute(&garden, 16., None);
        let cells: Vec<Cell> = layout.plots.iter().map(|plot| plot.cell).collect();
        assert_eq!(&cells[..2], &[(0, 0), (9, -9)], "saved beds stay put");
        assert_ne!(cells[2], (0, 0), "the clashing bed moved");
        assert!((0..3).all(|bed| layout.fits(bed, cells[bed])));
        // The same arrangement lays out the same way, and a new folder never
        // bumps a bed the user placed.
        let again = Layout::compute(&garden, 16., None);
        assert!(
            layout
                .plots
                .iter()
                .zip(&again.plots)
                .all(|(a, b)| a.cell == b.cell)
        );
        let mut more = notes();
        more.push(note("0new/n.md"));
        let mut grown = Garden::build(more, Vec::new());
        grown.positions = garden.positions.clone();
        let layout = Layout::compute(&grown, 16., None);
        let kept: Vec<Cell> = ["a", "b"]
            .iter()
            .filter_map(|folder| {
                let bed = grown.beds.iter().position(|bed| bed.folder == *folder)?;
                Some(layout.plots[bed].cell)
            })
            .collect();
        assert_eq!(kept, [(0, 0), (9, -9)]);
    }

    /// A garden with the root bed `""` of `root` notes and three one-folder beds of 4
    /// notes, arranged by hand side by side with a tile between them.
    fn arranged_beside_the_root(root: usize) -> Garden {
        let mut notes: Vec<_> = (0..root).map(|k| note(&format!("r{k}.md"))).collect();
        for folder in ["b", "c", "d"] {
            notes.extend((0..4).map(|k| note(&format!("{folder}/n{k}.md"))));
        }
        let mut garden = Garden::build(notes, Vec::new());
        garden.positions = BTreeMap::from([
            (String::new(), (0, 0)),
            ("b".to_owned(), (3, 0)),
            ("c".to_owned(), (6, 0)),
            ("d".to_owned(), (9, 0)),
        ]);
        garden
    }

    fn cells_of(garden: &Garden, layout: &Layout) -> BTreeMap<String, Cell> {
        garden
            .beds
            .iter()
            .zip(&layout.plots)
            .map(|(bed, plot)| (bed.folder.clone(), plot.cell))
            .collect()
    }

    #[test]
    fn a_root_bed_that_grows_into_a_neighbour_moves_only_that_neighbour() {
        // Four notes: a 2x2 slab, a tile clear of `b`. Nothing clashes.
        let small = arranged_beside_the_root(4);
        let before = cells_of(&small, &Layout::compute(&small, 16., None));
        assert_eq!(
            before, small.positions,
            "an arranged garden stands as arranged"
        );

        // Nine notes: a 3x3 slab, which now covers the tile `b` stood on.
        let grown = arranged_beside_the_root(9);
        let layout = Layout::compute(&grown, 16., None);
        let after = cells_of(&grown, &layout);
        assert_eq!(
            after[""],
            (0, 0),
            "the bed that grew stays where it was put"
        );
        assert_ne!(after["b"], (3, 0), "the bed it covers gives way");
        // The giving way must not land on, and so bump, a bed nobody touched.
        assert_eq!(after["c"], (6, 0));
        assert_eq!(after["d"], (9, 0));
        assert!((0..grown.beds.len()).all(|bed| layout.fits(bed, after[&grown.beds[bed].folder])));
    }

    #[test]
    fn a_bed_only_fits_cells_clear_of_the_others() {
        let garden = Garden::build(
            (0..8)
                .map(|index| note(&format!("a/n{index}.md")))
                .chain((0..8).map(|index| note(&format!("b/n{index}.md"))))
                .collect(),
            Vec::new(),
        );
        let layout = Layout::compute(&garden, 16., None);
        let (dx, dy) = (16. * scale::ISO_DX, 16. * scale::ISO_DY);
        let other = layout.plots[1].cell;
        assert!(!layout.fits(0, other), "not on top of another bed");
        assert!(!layout.fits(0, (other.0 + 1, other.1)), "nor beside it");
        assert!(layout.fits(0, (other.0 + 40, other.1 - 40)));
        // Packed by hand: a tile of ground between two slabs is enough.
        let width = layout.plots[1].cols as i32;
        assert!(!layout.fits(0, (other.0 + width, other.1)), "touching");
        assert!(
            layout.fits(0, (other.0 + width + 1, other.1)),
            "a tile apart"
        );
        assert!(
            layout.fits(0, layout.plots[0].cell),
            "its own cell is free to it"
        );
        // The pointer maps to tiles and back through the world's shift.
        let (x, y) = layout.plots[0].at(0.5, 0.5, dx, dy);
        let (u, v) = layout.tiles(x, y, dx, dy);
        let cell = layout.plots[0].cell;
        assert!(
            (u - (cell.0 as f32 + 0.5)).abs() < 1e-3 && (v - (cell.1 as f32 + 0.5)).abs() < 1e-3
        );
    }

    #[test]
    fn cell_markers_tile_the_slab() {
        let garden = Garden::build(
            (0..6)
                .map(|index| note(&format!("a/n{index}.md")))
                .collect(),
            Vec::new(),
        );
        let layout = Layout::compute(&garden, 16., None);
        let plot = &layout.plots[0];
        let (dx, dy) = (16. * scale::ISO_DX, 16. * scale::ISO_DY);
        let slab = plot.corners(dx, dy);
        assert_eq!(plot.cell_corners(0, 0, dx, dy)[0], slab[0]);
        assert_eq!(
            plot.cell_corners(plot.cols - 1, plot.rows - 1, dx, dy)[2],
            slab[2]
        );
        for row in 0..plot.rows {
            for col in 0..plot.cols {
                let cell = plot.cell_corners(col, row, dx, dy);
                if col + 1 < plot.cols {
                    let next = plot.cell_corners(col + 1, row, dx, dy);
                    assert_eq!(cell[1], next[0]);
                    assert_eq!(cell[2], next[3]);
                }
                if row + 1 < plot.rows {
                    let next = plot.cell_corners(col, row + 1, dx, dy);
                    assert_eq!(cell[3], next[0]);
                    assert_eq!(cell[2], next[1]);
                }
            }
        }
    }

    #[test]
    fn the_status_name_is_capped_so_the_facts_after_it_stay_on_the_bar() {
        assert_eq!(cap_title("Density", 56), "Density");
        let capped = cap_title(&"a".repeat(80), 56);
        assert_eq!(capped.chars().count(), 57);
        assert!(capped.ends_with('…'));
        // A narrow bar keeps room for the facts; a wide one does not cap needlessly.
        assert_eq!(cap_for_bar(640., 16.), 51);
        assert_eq!(cap_for_bar(1200., 16.), 128);
    }

    #[test]
    fn a_plant_fades_with_its_last_edit_and_stays_gray_past_30_days() {
        let day = 86_400 * 1_000_000_000_i64;
        let now = 400 * day;
        let aged = |days: i64| {
            let garden = Garden::build(
                vec![NoteSummary {
                    mtime_ns: now - days * day,
                    ..note("a.md")
                }],
                Vec::new(),
            );
            age_bucket(&garden.plants[0], now)
        };
        assert_eq!(aged(0), 0);
        assert_eq!(aged(15), 4);
        assert_eq!(aged(30), 7);
        assert_eq!(aged(90), 7, "an old note must not wrap round to fresh");
    }

    #[test]
    fn fading_keeps_the_green_hue_so_mid_age_plants_turn_gray_not_teal() {
        let colors = PlantColors {
            green: Hsla {
                h: 0.38,
                s: 0.5,
                l: 0.5,
                a: 1.,
            },
            gray: Hsla {
                h: 0.6,
                s: 0.05,
                l: 0.65,
                a: 1.,
            },
            border: Hsla::default(),
            accent: Hsla::default(),
            bloom: [Hsla::default(); 3],
            background: Hsla::default(),
            day: Daylight::off(),
        };
        let faded = fade(0.5, colors, 1.);
        assert_eq!(faded.h, colors.green.h);
        assert!((colors.gray.s..colors.green.s).contains(&faded.s));
    }

    #[test]
    fn a_note_grows_a_rose_a_lily_or_a_sunflower_by_its_file_name_alone() {
        // The folder and the extension are not part of the name, so moving a note
        // keeps its kind; renaming it grows something else.
        let garden = Garden::build(
            vec![note("a/Plan.md"), note("b/c/Plan.md"), note("Plan.md")],
            Vec::new(),
        );
        let kinds: Vec<Kind> = garden.plants.iter().map(|plant| plant.kind).collect();
        assert!(kinds.windows(2).all(|pair| pair[0] == pair[1]), "{kinds:?}");
        assert_eq!(Kind::of("Plan.md"), Kind::of("Plan.txt"));
        // A hash spreads the kinds, so neighbours differ and no kind is rare.
        let mut counts = [0usize; 3];
        for i in 0..300 {
            counts[Kind::of(&format!("Note {i}.md")) as usize] += 1;
        }
        assert!(counts.iter().all(|n| (70..=130).contains(n)), "{counts:?}");
    }

    #[test]
    fn the_welcome_garden_shows_more_than_one_kind_of_plant() {
        let kinds: BTreeSet<usize> = GardenPreview::demo()
            .garden
            .plants
            .iter()
            .map(|plant| plant.kind as usize)
            .collect();
        assert!(kinds.len() >= 2, "{kinds:?}");
    }

    #[test]
    fn a_frame_of_plants_paints_a_bounded_number_of_paths() {
        // Every kind at every age, dimmed or not, with and without leaves or a bloom: the
        // path count is a property of the code. 16 foliage batches of two paths, 24 heads
        // of three, and the selected plant's five.
        let p = |x: f32, y: f32| point(px(x), px(y));
        let mut plants = Plants::new();
        for kind in Kind::ALL {
            for bucket in 0..16 {
                for in_refs in [0, 1, 3, 12] {
                    let stand = Stand {
                        x: 10.,
                        base: 100.,
                        top: 60.,
                        lean: 1.,
                        seed: bucket as u64,
                        kind,
                        in_refs,
                        bucket,
                        selected: false,
                        sway: 0.,
                    };
                    plants.add(&stand, 16., &p);
                }
            }
        }
        assert_eq!(plants.batches(), 2 * 16 + 3 * 24 + 5);
    }

    #[test]
    fn heads_batch_by_kind_and_four_ages_and_fade_to_the_gray() {
        // The paint-call count is a property of the code: 3 kinds x 4 ages x dimmed.
        let keys: BTreeSet<usize> = Kind::ALL
            .iter()
            .flat_map(|&kind| (0..16).map(move |bucket| head_key(kind, bucket)))
            .collect();
        assert_eq!(keys.len(), 24);
        let hue = |h: f32| Hsla {
            h,
            s: 0.8,
            l: 0.5,
            a: 1.,
        };
        let colors = PlantColors {
            green: hue(0.38),
            gray: Hsla {
                h: 0.6,
                s: 0.05,
                l: 0.65,
                a: 1.,
            },
            border: Hsla::default(),
            accent: Hsla::default(),
            bloom: [hue(0.), hue(0.8), hue(0.14)],
            background: Hsla::default(),
            day: Daylight::off(),
        };
        for (kind, flower) in Kind::ALL.iter().zip(colors.bloom) {
            let fresh = head_color(head_key(*kind, 0), colors);
            let stale = head_color(head_key(*kind, 14), colors);
            let dimmed = head_color(head_key(*kind, 1), colors);
            let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
            assert!(near(fresh.h, flower.h) && near(fresh.s, flower.s) && fresh.a == 1.);
            // A month without an edit: its own hue, the gray's saturation and lightness.
            assert!(near(stale.h, flower.h) && near(stale.s, 0.05) && near(stale.l, 0.65));
            assert_eq!(dimmed.a, 0.35);
        }
    }

    #[gpui_kit::test]
    fn a_fresh_head_never_reads_as_a_gray_one_at_any_hour_on_either_theme(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            for mode in [app_runtime::Theme::Dark, app_runtime::Theme::Light] {
                crate::theme::init(cx, &mode, &[]);
                for minutes in (0..1440).step_by(30) {
                    let colors = PlantColors::of(
                        gpui_kit::component::Theme::global(cx),
                        Daylight::at(minutes, 100),
                    )
                    .graded();
                    for kind in Kind::ALL {
                        let fresh = head_color(head_key(kind, 0), colors);
                        let stale = head_color(head_key(kind, 14), colors);
                        // A month on, a head is the gray: paler and a different lightness.
                        // At golden hour the hour tints the gray itself, so the gap is
                        // narrowest there; it never closes below a seventh of the scale.
                        let gap = (fresh.s - stale.s).hypot(fresh.l - stale.l);
                        assert!(
                            gap > 0.15,
                            "{kind:?} at {minutes}: fresh {fresh:?} against stale {stale:?}"
                        );
                    }
                }
            }
        });
    }

    #[test]
    fn opening_the_garden_selects_nothing_until_the_keyboard_asks() {
        let mut view = GardenView::default();
        let garden = Garden::build(vec![note("a.md")], Vec::new());
        let layout = Layout::compute(&garden, 14., None);
        view.set(Ok((garden, layout)), 1);
        assert_eq!(view.focus, None);
    }

    #[test]
    fn a_reload_keeps_the_selection_on_its_note() {
        // What a load hands over: the world and its layout.
        let loaded = |notes| {
            let garden = Garden::build(notes, Vec::new());
            let layout = Layout::compute(&garden, 14., None);
            Ok((garden, layout))
        };
        let mut view = GardenView::default();
        view.set(loaded(vec![note("b.md")]), 1);
        view.focus = Some(0);
        view.hover = Some(0);
        // A new note sorts in front of b.md, so b.md's index moves.
        view.set(loaded(vec![note("a.md"), note("b.md")]), 2);
        assert_eq!(view.focus, Some(1));
        assert_eq!(view.hover, None);
        assert_eq!(view.epoch, Some(2), "the view knows which vault it shows");
        // A note that left the vault takes the selection with it.
        view.set(loaded(vec![note("a.md")]), 3);
        assert_eq!(view.focus, None);
        // A failed read has no epoch, so the next visit tries again.
        view.set(Err("no index".to_owned()), 4);
        assert_eq!(view.epoch, None);
    }

    #[test]
    fn a_reload_that_grows_the_leftmost_bed_does_not_slide_the_world_on_screen() {
        let load = |count: usize| {
            let notes = (0..count).map(|k| note(&format!("n{k}.md"))).collect();
            let garden = Garden::build(notes, Vec::new());
            let layout = Layout::compute(&garden, 16., None);
            Ok((garden, layout))
        };
        let mut view = GardenView::default();
        view.set(load(4), 1);
        // A pane smaller than the world, so the pan is the user's own.
        *view.bounds.borrow_mut() =
            Some(Bounds::new(point(px(0.), px(0.)), size(px(80.), px(80.))));
        view.pan_to((-10., -10.));
        view.target = Some((-30., -20.));
        let corner = |view: &GardenView| {
            let (x, y) = view.pan();
            let layout = view.layout.borrow();
            (x + layout.plots[0].top_x, y + layout.plots[0].top_y)
        };
        let before = corner(&view);

        // Nine notes: a taller slab, which reaches further left and moves the world's origin.
        let old_shift = view.layout.borrow().shift;
        view.set(load(9), 2);
        let new_shift = view.layout.borrow().shift;
        assert_ne!(new_shift, old_shift, "the world's origin did move");
        let after = corner(&view);
        assert!(
            (after.0 - before.0).abs() < 0.01 && (after.1 - before.1).abs() < 0.01,
            "the bed stands where it stood: {before:?} then {after:?}"
        );
        let target = view.target.expect("the glide's target");
        assert!((target.0 - (-30. + old_shift.0 - new_shift.0)).abs() < 0.01);
    }

    #[test]
    fn beds_gather_round_the_middle_not_on_a_shelf_and_labels_never_overlap() {
        let notes = ["a", "b", "c", "d", "e"]
            .iter()
            .flat_map(|folder| (0..4).map(move |index| note(&format!("{folder}/n{index}.md"))))
            .collect();
        let garden = Garden::build(notes, Vec::new());
        let layout = Layout::compute(&garden, 16., None);
        assert_eq!(layout.plots.len(), 5);
        // Neither one row nor one column: the beds spread both ways.
        let spread = |at: fn(&Plot) -> f32| {
            let values: Vec<f32> = layout.plots.iter().map(at).collect();
            values.iter().copied().fold(f32::MIN, f32::max)
                - values.iter().copied().fold(f32::MAX, f32::min)
        };
        let depth = 16. * scale::ISO_DY * 4.;
        assert!(spread(|plot| plot.top_y) > depth, "beds on one shelf");
        assert!(
            spread(|plot| plot.top_x) > 16. * scale::ISO_DX * 4.,
            "beds in one column"
        );
        for (a, first) in layout.labels.iter().enumerate() {
            for second in &layout.labels[a + 1..] {
                let apart = first.x + first.width <= second.x
                    || second.x + second.width <= first.x
                    || (first.y - second.y).abs() >= 16. * scale::X6;
                assert!(apart, "labels overlap");
            }
        }
    }

    #[test]
    fn the_welcome_garden_preview_fits_its_stage_with_real_beds_and_labels() {
        let preview = GardenPreview::demo();
        assert_eq!(preview.garden.plants.len(), 6);
        let layout = Layout::compute(&preview.garden, 16., None);
        let labels: Vec<(&str, usize)> = layout
            .labels
            .iter()
            .map(|label| (label.name.as_str(), label.count))
            .collect();
        assert_eq!(labels, [("Reading", 2), ("Uni", 4)]);
        assert!(!layout.trees.is_empty());
        let bounds = preview_bounds(&layout, 16.);
        let (width, height) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
        let stage = (
            16. * scale::DIALOG - 32. - 2.,
            16. * scale::WELCOME_STAGE - 2.,
        );
        assert!(
            width <= stage.0 && height <= stage.1,
            "preview {width}x{height} does not fit {:?}",
            stage
        );
    }

    #[test]
    fn no_bed_label_lands_on_a_plant() {
        // Each label hangs under its own slab, clear of every neighbour's stems.
        let notes = (0..30)
            .map(|index| NoteSummary {
                size: 20_000,
                ..note(&format!("big/n{index}.md"))
            })
            .chain((0..3).map(|index| note(&format!("small/n{index}.md"))))
            .collect();
        let garden = Garden::build(notes, Vec::new());
        let layout = Layout::compute(&garden, 16., None);
        for label in &layout.labels {
            let bottom = label.y + 16. * scale::X6;
            for spot in &layout.spots {
                let tip = spot.top - 16. * scale::X2;
                let beside = spot.x >= label.x && spot.x <= label.x + label.width;
                // Plants on an earlier shelf end above the label; only a plant that
                // reaches into its band can be covered.
                let covered = beside && spot.base > label.y && tip < bottom;
                assert!(!covered, "a label over plant {}", spot.index);
            }
        }
    }
}
