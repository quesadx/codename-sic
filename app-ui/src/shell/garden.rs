//! The Garden: notes as plants on folder beds, references as leaves and roots.

use super::*;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use super::panes::pane_index;
use gpui_kit::{Bounds, MouseButton, MouseDownEvent, MouseMoveEvent, PathBuilder, Point, canvas};

/// A loaded garden, ordered bed by bed so a plant index is also its display order.
#[derive(Clone)]
pub(super) struct Garden {
    pub plants: Vec<Plant>,
    beds: Vec<Bed>,
    adjacency: Vec<Vec<usize>>,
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
    scroll: ScrollHandle,
}

impl Default for GardenView {
    fn default() -> Self {
        Self {
            state: GardenLoad::Loading,
            hover: None,
            focus: None,
            layout: Rc::new(RefCell::new(Layout::default())),
            bounds: Rc::new(RefCell::new(None)),
            scroll: ScrollHandle::new(),
        }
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

#[derive(Default)]
struct Layout {
    /// One per plant, in plant order, so `spots[index]` is that plant's spot.
    spots: Vec<Spot>,
    plots: Vec<Plot>,
    /// Positions into `spots`, back rows first so front plants paint over back ones.
    paint_order: Vec<usize>,
    labels: Vec<BedLabel>,
    width: f32,
    height: f32,
}

struct BedLabel {
    text: String,
    x: f32,
    y: f32,
    width: f32,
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

/// One plot before placement: a bed, or one stacked chunk of a huge bed.
struct Chunk {
    label: Option<String>,
    start: usize,
    count: usize,
    cols: usize,
    rows: usize,
    /// How far the tallest stem rises above the plot's top corner.
    headroom: f32,
    cell: f32,
    seed: u64,
    /// How far this plot sits below its shelf's top line, so shelves stagger.
    drop: f32,
}

/// One folder bed as a rhombus slab: `top_x/top_y` is its top corner, and the
/// other corners follow from `cols`/`rows` at the ISO pitch.
struct Plot {
    top_x: f32,
    top_y: f32,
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

    /// Top, right, bottom, left. Each corner is pushed out a little by the bed's
    /// seed, so no bed is a perfect rhombus; the pushes stay inside the gaps.
    fn corners(&self, dx: f32, dy: f32) -> [(f32, f32); 4] {
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        let by = |lane: u32, span: f32| (jitter(self.seed, lane) - 0.5) * span;
        let out = |lane: u32, span: f32| jitter(self.seed, lane) * span;
        let (top, right) = (self.at(0., 0., dx, dy), self.at(cols, 0., dx, dy));
        let (bottom, left) = (self.at(cols, rows, dx, dy), self.at(0., rows, dx, dy));
        [
            (top.0 + by(10, dx * 0.3), top.1 - out(11, dy * 0.4)),
            (right.0 + out(12, dx * 0.15), right.1 + by(13, dy * 0.4)),
            (bottom.0 + by(14, dx * 0.3), bottom.1 + out(15, dy * 0.3)),
            (left.0 - out(16, dx * 0.15), left.1 + by(17, dy * 0.4)),
        ]
    }
}

impl Layout {
    /// Lay out folder plots for the current content width: each bed is a
    /// squarish grid in plot coordinates, projected 2:1. Plots flow left to
    /// right in shelves, and a bed that outgrows the width wraps into stacked
    /// plots under its one label.
    ///
    /// shortcut: plots are recomputed from the loaded garden on every render, upgrade when a profiled 1,000-note vault shows layout cost on the frame path.
    fn compute(garden: &Garden, width: f32, rem: f32) -> Self {
        let pad = rem * scale::X5;
        let dx = rem * scale::ISO_DX;
        let dy = rem * scale::ISO_DY;
        let bed_label = rem * scale::X6;
        let skirt = rem * scale::X2;
        // Wider than a corner's push (0.15 DX), so neighbouring beds never merge.
        let gap = rem * scale::X4;
        // A bloom sits above the stem tip, and a nudged plant can stand half a tile back.
        let tip = rem * scale::X5 + dy * 0.5;
        let available = (width - pad * 2.).max(dx * 2.);
        // A plot is `(cols + rows) * DX` wide, so the budget is on that sum.
        let max_sum = ((available / dx).floor() as usize).max(2);

        let mut chunks = Vec::new();
        for bed in &garden.beds {
            // Half the budget keeps a wrapped chunk two rows deep, so a crowded
            // bed reads as square plots, not thin slivers.
            let cols = ((bed.len as f32).sqrt().ceil() as usize).min((max_sum / 2).max(1));
            let capacity = cols * (max_sum - cols);
            let mut offset = 0;
            while offset < bed.len {
                let count = capacity.min(bed.len - offset);
                let cols = cols.min(count);
                let rows = count.div_ceil(cols);
                let start = bed.start + offset;
                // Only stems taller than their distance from the top corner
                // reach above the plot, so only they need headroom.
                let headroom = (0..count)
                    .map(|k| {
                        stem_height(garden.plants[start + k].size, rem) + tip
                            - (k % cols + k / cols + 1) as f32 * dy
                    })
                    .fold(0., f32::max);
                chunks.push(Chunk {
                    label: (offset == 0)
                        .then(|| format!("{} - {}", folder_label(&bed.folder), bed.len)),
                    start,
                    count,
                    cols,
                    rows,
                    headroom,
                    // A one-plant bed still leaves room for its folder label.
                    cell: ((cols + rows) as f32 * dx).max(3. * dx).min(available),
                    seed: bed.seed.wrapping_add(offset as u64),
                    drop: jitter(bed.seed.wrapping_add(offset as u64), 7) * rem * scale::X7,
                });
                offset += count;
            }
        }

        let mut layout = Layout {
            width,
            ..Layout::default()
        };
        // Room above the first shelf for the selection's name chip.
        let mut y = rem * scale::X8;
        let mut rest = &chunks[..];
        while !rest.is_empty() {
            let mut used = rest[0].cell;
            let mut count = 1;
            while count < rest.len() && used + gap + rest[count].cell <= available {
                used += gap + rest[count].cell;
                count += 1;
            }
            let (shelf, next) = rest.split_at(count);
            rest = next;
            // Plots on a shelf start on one line but sit a little lower by turns, and
            // each label hugs its own plot, so the shelf reads as a bed, not a table.
            let headroom = shelf.iter().map(|chunk| chunk.headroom).fold(0., f32::max);
            let depth = shelf
                .iter()
                .map(|chunk| chunk.drop + (chunk.cols + chunk.rows) as f32 * dy)
                .fold(0., f32::max);
            let shelf_top = y + bed_label + headroom;
            let mut x = pad;
            for chunk in shelf {
                let top_y = shelf_top + chunk.drop;
                if let Some(text) = &chunk.label {
                    layout.labels.push(BedLabel {
                        text: text.clone(),
                        x,
                        y: top_y - chunk.headroom - bed_label,
                        width: chunk.cell,
                    });
                }
                let top_x = x
                    + chunk.rows as f32 * dx
                    + (chunk.cell - (chunk.cols + chunk.rows) as f32 * dx) / 2.;
                let plot = layout.plots.len();
                layout.plots.push(Plot {
                    top_x,
                    top_y,
                    cols: chunk.cols,
                    rows: chunk.rows,
                    count: chunk.count,
                    seed: chunk.seed,
                });
                for k in 0..chunk.count {
                    let index = chunk.start + k;
                    let plant = &garden.plants[index];
                    let (col, row) = (k % chunk.cols, k / chunk.cols);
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
                x += chunk.cell + gap;
            }
            // The bottom corner may be pushed 0.3 DY past the slab, under the skirt.
            y = shelf_top + depth + dy * 0.3 + skirt + gap;
        }
        let mut paint_order: Vec<usize> = (0..layout.spots.len()).collect();
        // Back to front by where each plant really stands, nudges included.
        paint_order.sort_by(|&a, &b| {
            let (a, b) = (&layout.spots[a], &layout.spots[b]);
            (a.plot.cmp(&b.plot))
                .then(a.base.total_cmp(&b.base))
                .then(a.x.total_cmp(&b.x))
        });
        layout.paint_order = paint_order;
        // The last shelf's gap is scroll space nobody can see.
        layout.height = y - gap;
        layout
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

#[derive(Clone, Copy)]
struct PlantColors {
    green: Hsla,
    gray: Hsla,
    border: Hsla,
    accent: Hsla,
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
        self.open_garden_tab();
        self.load_garden(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn close_garden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.garden_index() else {
            return;
        };
        self.close_view_tab(index, window, cx);
    }

    /// Query notes, links and their resolved edges off the UI thread.
    pub(super) fn load_garden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.garden_load_id = self.garden_load_id.wrapping_add(1);
        let load_id = self.garden_load_id;
        let Some((vault, index_path)) = self
            .vault
            .as_ref()
            .map(|view| (view.vault.clone(), self.index_path.clone()))
        else {
            if let Some(view) = self.garden_view_mut() {
                view.set(Ok(Garden {
                    plants: Vec::new(),
                    beds: Vec::new(),
                    adjacency: Vec::new(),
                }));
            }
            cx.notify();
            return;
        };
        if let Some(view) = self.garden_view_mut()
            && !matches!(view.state, GardenLoad::Loaded(_))
        {
            view.state = GardenLoad::Loading;
        }
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let index = pane_index(&vault, index_path.as_deref())?;
                    let notes = index.note_summaries().map_err(|error| error.to_string())?;
                    let edges = index.link_edges().map_err(|error| error.to_string())?;
                    Ok(Garden::build(notes, edges))
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.garden_load_id != load_id {
                    return;
                }
                if let Some(view) = shell.garden_view_mut() {
                    view.set(result);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The Garden surface: bed labels and a canvas that paints the rest.
    pub(super) fn garden_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(view) = self.garden_view() else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let colors = PlantColors {
            green: theme.colors.success,
            gray: theme.muted_foreground,
            border: theme.border,
            accent: crate::theme::accent(theme),
        };
        let rem = f32::from(window.rem_size());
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
                let width = self.content_width(window, rem);
                *view.layout.borrow_mut() = Layout::compute(garden.as_ref(), width, rem);
                let height = view.layout.borrow().height;
                let selected = view.hover.or(view.focus);
                let foreground = theme.foreground;
                let layout = view.layout.clone();
                let bounds = view.bounds.clone();
                let paint_garden = garden.clone();
                let hover_layout = view.layout.clone();
                let hover_bounds = view.bounds.clone();
                let click_layout = view.layout.clone();
                let click_bounds = view.bounds.clone();
                let scroll = view.scroll.clone();
                let smooth = self.layout.smooth_scroll;

                let mut content = div()
                    .id("garden")
                    .test_support()
                    .relative()
                    .w_full()
                    .h(px(height))
                    .overflow_hidden()
                    .when(view.hover.is_some(), |garden| garden.cursor_pointer())
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if !*hovered
                            && let Some(view) = this.garden_view_mut()
                            && view.hover.take().is_some()
                        {
                            cx.notify();
                        }
                    }))
                    .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                        let hit = garden_hit(&hover_bounds, &hover_layout, event.position, rem);
                        if let Some(view) = this.garden_view_mut()
                            && view.hover != hit
                        {
                            view.hover = hit;
                            cx.notify();
                        }
                    }))
                    // The pointer stays put while the soil moves, so a wheel turn
                    // drops the hover instead of naming the plant that left it.
                    .on_scroll(cx.listener(|this, _: &ScrollEvent, _, cx| {
                        if let Some(view) = this.garden_view_mut()
                            && view.hover.take().is_some()
                        {
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            let Some(hit) =
                                garden_hit(&click_bounds, &click_layout, event.position, rem)
                            else {
                                return;
                            };
                            let path = this.garden_view_mut().and_then(|view| {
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
                            move |canvas_bounds, _, _| {
                                *bounds.borrow_mut() = Some(canvas_bounds);
                            },
                            move |bounds, _, window, _| {
                                paint(
                                    &layout.borrow(),
                                    &paint_garden,
                                    colors,
                                    selected,
                                    bounds.origin,
                                    window,
                                );
                            },
                        )
                        .size_full(),
                    );

                {
                    let layout = view.layout.borrow();
                    for label in &layout.labels {
                        content = content.child(
                            div()
                                .absolute()
                                .left(px(label.x))
                                .top(px(label.y))
                                .max_w(px(label.width))
                                .truncate()
                                .text_xs()
                                // Roots pass under the label.
                                .bg(theme.background)
                                .text_color(muted)
                                .child(label.text.clone()),
                        );
                    }
                    // Only the selection is named, in a chip above its tip, so no
                    // resting text paints over a plant; the status bar says it too.
                    // The wrapper centres the chip on the stem, as wide as the pane
                    // allows around it.
                    if let Some(spot) = selected.and_then(|index| layout.spot(index)) {
                        let width =
                            (2. * spot.x.min(layout.width - spot.x)).min(rem * scale::X32 * 2.5);
                        content = content.child(
                            div()
                                .absolute()
                                .left(px(spot.x - width / 2.))
                                .top(px((spot.top - rem * (scale::X6 + scale::X3)).max(0.)))
                                .w(px(width))
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .min_w_0()
                                        .h(px(rem * scale::X6))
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
                div()
                    .id("garden-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .map(|area| super::motion::smooth_wheel(area, &scroll, smooth))
                    .child(content)
                    .into_any_element()
            }
        }
    }

    /// Keyboard focus stays in the garden while a plant is selected.
    pub(super) fn garden_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((state, focus)) = self
            .garden_view()
            .map(|view| (view.state.clone(), view.focus))
        else {
            return;
        };
        let GardenLoad::Loaded(garden) = state else {
            if key == "escape" {
                self.close_garden(window, cx);
            }
            return;
        };
        let count = garden.plants.len();
        if key == "escape" {
            self.close_garden(window, cx);
            return;
        }
        // An empty garden has nowhere to move; arrows and Enter leave it open.
        if count == 0 {
            return;
        }
        match key {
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
                    self.reveal_garden_plant(next, window);
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    /// Scroll a keyboard-selected plant into view, with a margin.
    fn reveal_garden_plant(&self, index: usize, window: &Window) {
        let Some(view) = self.garden_view() else {
            return;
        };
        let spot = {
            let layout = view.layout.borrow();
            layout.spot(index).map(|spot| (spot.top, spot.base))
        };
        let Some((top, base)) = spot else {
            return;
        };
        let rem = f32::from(window.rem_size());
        let bounds = view.scroll.bounds();
        let height = f32::from(bounds.size.height);
        if height <= 0. {
            return;
        }
        let offset = view.scroll.offset();
        let view_top = -f32::from(offset.y);
        let margin = rem * 1.5;
        let target_top = top - margin;
        let target_bottom = base + margin;
        let new_top = if target_top < view_top {
            target_top
        } else if target_bottom > view_top + height {
            target_bottom - height
        } else {
            return;
        };
        let max = f32::from(view.scroll.max_offset().y).abs();
        let y = (-new_top).clamp(-max, 0.);
        view.scroll.set_offset(point(offset.x, px(y)));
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
        Some(match selected {
            Some(plant) => vec![
                status_title(&plant.title, window),
                count_label(plant.in_refs, "reference"),
                edited_label(plant.mtime_ns),
            ],
            None => vec![count_label(garden.plants.len(), "plant")],
        })
    }

    /// Content width in px, mirroring the sidebar and rail layout.
    fn content_width(&self, window: &Window, rem: f32) -> f32 {
        let viewport = f32::from(window.viewport_size().width);
        if self.vault.is_none() && self.error.is_none() {
            return viewport;
        }
        // The rail stays when the sidebar hides, so only the panel's width goes.
        let panel = if self.layout.sidebar {
            self.sidebar_width
        } else {
            0.
        };
        (viewport - rem * (panel + scale::BAR)).max(rem * scale::X32)
    }
}

impl GardenView {
    /// Take a load result. A reload can renumber plants (a new note, a rename),
    /// so the keyboard selection follows its note's path, not its old index;
    /// the next mouse move finds the hover again.
    fn set(&mut self, result: Result<Garden, String>) {
        let focused = match &self.state {
            GardenLoad::Loaded(garden) => self
                .focus
                .and_then(|index| garden.plants.get(index))
                .map(|plant| plant.path.clone()),
            _ => None,
        };
        self.hover = None;
        self.focus = None;
        self.state = match result {
            Ok(garden) => {
                self.focus = focused
                    .and_then(|path| garden.plants.iter().position(|plant| plant.path == path));
                GardenLoad::Loaded(Rc::new(garden))
            }
            Err(error) => GardenLoad::Error(error),
        };
    }
}

fn garden_hit(
    bounds: &Rc<RefCell<Option<Bounds<Pixels>>>>,
    layout: &Rc<RefCell<Layout>>,
    position: Point<Pixels>,
    rem: f32,
) -> Option<usize> {
    let bounds = *bounds.borrow();
    let bounds = bounds?;
    let x = f32::from(position.x - bounds.origin.x);
    let y = f32::from(position.y - bounds.origin.y);
    layout.borrow().hit(x, y, rem)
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
    selected: Option<usize>,
    origin: Point<Pixels>,
    window: &mut Window,
) {
    let rem = f32::from(window.rem_size());
    let ox = f32::from(origin.x);
    let oy = f32::from(origin.y);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as i64);

    let dx = rem * scale::ISO_DX;
    let dy = rem * scale::ISO_DY;
    let skirt = rem * scale::X2;
    let p = |x: f32, y: f32| point(px(x + ox), px(y + oy));

    // Soil slabs: three flat steps of the border token, no tile edges (the
    // outline alone reads cleaner at 1,000 notes).
    let mut tops = PathBuilder::fill();
    let mut left_faces = PathBuilder::fill();
    let mut right_faces = PathBuilder::fill();
    let mut outlines = PathBuilder::stroke(px(scale::HAIRLINE_PX));
    // What grows on the soil, batched across every plot: it thickens with the bed.
    let mut tufts = PathBuilder::stroke(px(scale::HAIRLINE_PX));
    let mut pebbles = PathBuilder::fill();
    let mut bush_body = PathBuilder::fill();
    let mut bush_light = PathBuilder::fill();
    let blob = |path: &mut PathBuilder, x: f32, y: f32, rx: f32, ry: f32| {
        let ring: Vec<_> = (0..8)
            .map(|k| {
                let angle = k as f32 * std::f32::consts::FRAC_PI_4;
                p(x + rx * angle.cos(), y + ry * angle.sin())
            })
            .collect();
        path.add_polygon(&ring, true);
    };
    for plot in &layout.plots {
        let corners = plot.corners(dx, dy);
        let [top, right, bottom, left] = corners;
        tops.add_polygon(&corners.map(|(x, y)| p(x, y)), true);
        left_faces.add_polygon(
            &[
                p(left.0, left.1),
                p(bottom.0, bottom.1),
                p(bottom.0, bottom.1 + skirt),
                p(left.0, left.1 + skirt),
            ],
            true,
        );
        right_faces.add_polygon(
            &[
                p(bottom.0, bottom.1),
                p(right.0, right.1),
                p(right.0, right.1 + skirt),
                p(bottom.0, bottom.1 + skirt),
            ],
            true,
        );
        outlines.move_to(p(top.0, top.1));
        for corner in [right, bottom, left, top] {
            outlines.line_to(p(corner.0, corner.1));
        }

        let (cols, rows) = (plot.cols as f32, plot.rows as f32);
        let lane = |n: u32| jitter(plot.seed, 100 + n);
        // Grass: a handful on a lone plant, two tufts per plant on a full bed.
        for i in 0..(plot.count * 2).max(5) as u32 {
            let (x, y) = plot.at(lane(i * 4) * cols, lane(i * 4 + 1) * rows, dx, dy);
            let height = rem * (0.25 + lane(i * 4 + 2) * 0.25);
            let lean = (lane(i * 4 + 3) - 0.5) * rem * 0.16;
            for (side, tall) in [(-0.16, 0.6), (-0.05, 1.), (0.06, 0.8), (0.17, 0.55)] {
                tufts.move_to(p(x + side * rem, y));
                tufts.line_to(p(x + side * rem * 1.5 + lean, y - height * tall));
            }
        }
        // Pebbles: flat diamonds, one per three plants.
        for i in 0..(plot.count / 3) as u32 {
            let (x, y) = plot.at(lane(1000 + i * 3) * cols, lane(1001 + i * 3) * rows, dx, dy);
            let r = rem * (0.06 + lane(1002 + i * 3) * 0.06);
            pebbles.add_polygon(
                &[
                    p(x, y - r * 0.5),
                    p(x + r, y),
                    p(x, y + r * 0.5),
                    p(x - r, y),
                ],
                true,
            );
        }
        // Bushes line the two back edges from three plants: one more per three, up
        // to eight, so a full bed has a hedge and a new one is bare.
        for i in 0..(plot.count / 3).min(8) as u32 {
            let t = 0.1 + 0.8 * lane(2000 + i);
            let (u, v) = if i % 2 == 0 {
                (0.2, rows * t)
            } else {
                (cols * t, 0.2)
            };
            let (x, y) = plot.at(u, v, dx, dy);
            let rx = rem * (0.4 + lane(3000 + i) * 0.3);
            blob(&mut bush_body, x, y - rx * 0.3, rx, rx * 0.6);
            blob(
                &mut bush_light,
                x - rx * 0.2,
                y - rx * 0.45,
                rx * 0.55,
                rx * 0.35,
            );
        }
    }
    for (path, color) in [
        (tops, colors.border.opacity(0.25)),
        (right_faces, colors.border.opacity(0.45)),
        (left_faces, colors.border.opacity(0.65)),
    ] {
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
    if let Ok(path) = outlines.build() {
        window.paint_path(path, colors.border);
    }
    for (path, color) in [
        (pebbles, colors.border),
        (tufts, colors.green.opacity(0.55)),
        (bush_body, colors.green.opacity(0.45)),
        (bush_light, colors.green.opacity(0.85)),
    ] {
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }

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
    // Batched by quantized age bucket (x dimmed), so the paint-call count is a
    // property of the code, not of the vault size. The selected plant is kept
    // apart and painted last, in the accent.
    // Stems are plants, not UI lines, so they are a touch heavier than a hairline.
    let stem_width = px(scale::HAIRLINE_PX * 1.5);
    let mut stems: BTreeMap<usize, PathBuilder> = BTreeMap::new();
    let mut leaves: BTreeMap<usize, PathBuilder> = BTreeMap::new();
    let mut selected_stem = PathBuilder::stroke(stem_width);
    let mut selected_leaves = PathBuilder::fill();
    for &position in &layout.paint_order {
        let spot = &layout.spots[position];
        let plant = &garden.plants[spot.index];
        let is_selected = selected == Some(spot.index);
        let dimmed = selected.is_some() && !is_selected && !connected[spot.index];
        let bucket = age_bucket(plant, now) * 2 + dimmed as usize;
        let stem = if is_selected {
            &mut selected_stem
        } else {
            stems
                .entry(bucket)
                .or_insert_with(|| PathBuilder::stroke(stem_width))
        };
        let lean = (jitter(plant.seed, 0) - 0.5) * rem * 0.5;
        let height = spot.base - spot.top;
        let top_y = spot.top;
        let top_x = spot.x + lean;

        stem.move_to(p(spot.x, spot.base));
        stem.curve_to(
            p(top_x, top_y),
            p(spot.x + lean * 0.4, (spot.base + top_y) * 0.5),
        );

        // shortcut: drawn leaves cap at stem spacing so short stems stay readable,
        // upgrade when leaf count on tiny plants needs to stay exact.
        let leaf_count = plant
            .in_refs
            .min(12)
            .min(((height / (rem * 0.5)) as usize).max(1));
        let leaf_path = if is_selected {
            &mut selected_leaves
        } else {
            leaves.entry(bucket).or_insert_with(PathBuilder::fill)
        };
        for leaf in 0..leaf_count {
            let t = (leaf + 1) as f32 / (leaf_count + 1) as f32;
            // Follow the stem's curve so leaves sit on it, not beside it.
            let attach_x = spot.x + lean * (0.8 * t * (1. - t) + t * t);
            let attach_y = spot.base - height * t;
            // Flat diamonds along the plot axes, alternating sides up the stem.
            let (axis_x, axis_y) = if leaf % 2 == 0 { (1., 0.5) } else { (-1., 0.5) };
            // Leaves alternate sides, so one may reach past the next attachment.
            let spacing = height / (leaf_count + 1) as f32;
            let length = (spacing * 1.6).clamp(rem * 0.3, rem * 0.8)
                * (0.85 + jitter(plant.seed, leaf as u32 + 9) * 0.2);
            let width = (length * 0.3).clamp(rem * 0.08, rem * 0.2);
            let (mid_x, mid_y) = (
                attach_x + axis_x * length * 0.5,
                attach_y + axis_y * length * 0.5,
            );
            leaf_path.add_polygon(
                &[
                    p(attach_x, attach_y),
                    p(mid_x - axis_y * width, mid_y + axis_x * width),
                    p(attach_x + axis_x * length, attach_y + axis_y * length),
                    p(mid_x + axis_y * width, mid_y - axis_x * width),
                ],
                true,
            );
        }
        let flower = (height * 0.08).clamp(rem * 0.12, rem * 0.22);
        let diamond = |path: &mut PathBuilder, x: f32, y: f32, r: f32| {
            path.add_polygon(&[p(x, y - r), p(x + r, y), p(x, y + r), p(x - r, y)], true);
        };
        // Three references open the bud into a bloom: four petals round the heart.
        if plant.in_refs >= 3 {
            let reach = flower * 1.7;
            for (ox, oy) in [
                (reach, 0.),
                (-reach, 0.),
                (0., -reach * 0.6),
                (0., reach * 0.6),
            ] {
                diamond(leaf_path, top_x + ox, top_y + oy, flower * 0.8);
            }
        }
        diamond(leaf_path, top_x, top_y, flower);
    }
    for (bucket, path) in stems {
        if let Ok(path) = path.build() {
            window.paint_path(path, bucket_color(bucket, colors));
        }
    }
    for (bucket, path) in leaves {
        if let Ok(path) = path.build() {
            window.paint_path(path, bucket_color(bucket, colors));
        }
    }
    if selected.is_some() {
        if let Ok(path) = selected_stem.build() {
            window.paint_path(path, colors.accent);
        }
        if let Ok(path) = selected_leaves.build() {
            window.paint_path(path, colors.accent);
        }
    }

    // The selected tile outlined in accent: one marker, iso-native.
    if let Some(selected) = selected
        && let Some(spot) = layout.spot(selected)
    {
        let mut marker = PathBuilder::stroke(px(scale::HAIRLINE_PX));
        let diamond = [
            (spot.x, spot.base - dy),
            (spot.x + dx, spot.base),
            (spot.x, spot.base + dy),
            (spot.x - dx, spot.base),
            (spot.x, spot.base - dy),
        ];
        marker.move_to(p(diamond[0].0, diamond[0].1));
        for (x, y) in diamond[1..].iter().copied() {
            marker.line_to(p(x, y));
        }
        if let Ok(path) = marker.build() {
            window.paint_path(path, colors.accent);
        }
    }
}

/// Age quantized to 8 steps between fresh and stale, for paint batching.
fn age_bucket(plant: &Plant, now: i64) -> usize {
    let age = (now - plant.mtime_ns).max(0) as f32 / (30. * 86_400. * 1e9);
    (age.clamp(0., 1.) * 8.) as usize % 8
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
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Hsla {
        h: colors.green.h,
        s: mix(colors.green.s, colors.gray.s),
        l: mix(colors.green.l, colors.gray.l),
        a: alpha,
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
        let layout = Layout::compute(&garden, 800., 16.);
        assert_eq!(layout.labels[0].text, "Vault root - 5");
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
    fn plots_fit_the_content_width_at_any_vault_size() {
        for count in [0, 1, 12, 100, 1_000] {
            let garden = Garden::build(
                (0..count)
                    .map(|index| note(&format!("n{index}.md")))
                    .collect(),
                Vec::new(),
            );
            for (width, rem) in [(640., 16.), (1200., 16.), (1200., 20.)] {
                let layout = Layout::compute(&garden, width, rem);
                assert_eq!(layout.spots.len(), count, "{count} notes at {width}px");
                let dx = rem * scale::ISO_DX;
                for plot in &layout.plots {
                    assert!(
                        plot.top_x - plot.rows as f32 * dx >= 0.,
                        "{count} at {width}"
                    );
                    assert!(
                        plot.top_x + plot.cols as f32 * dx <= width,
                        "{count} at {width}"
                    );
                }
                for spot in &layout.spots {
                    assert!(spot.x >= 0. && spot.x <= width, "{count} at {width}");
                }
            }
        }
    }

    #[test]
    fn painter_order_is_back_rows_first() {
        let garden = Garden::build(
            (0..12).map(|index| note(&format!("n{index}.md"))).collect(),
            Vec::new(),
        );
        let layout = Layout::compute(&garden, 1200., 16.);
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
        let layout = Layout::compute(&garden, 800., 14.);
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
        let layout = Layout::compute(&garden, 1200., 16.);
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
        let again = Layout::compute(&garden, 1200., 16.);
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
    fn a_beds_corners_are_pushed_out_but_stay_clear_of_its_neighbours() {
        let garden = Garden::build(
            (0..8)
                .map(|index| note(&format!("a/n{index}.md")))
                .collect(),
            Vec::new(),
        );
        let layout = Layout::compute(&garden, 1200., 16.);
        let plot = &layout.plots[0];
        let (dx, dy) = (16. * scale::ISO_DX, 16. * scale::ISO_DY);
        let [top, right, _, left] = plot.corners(dx, dy);
        let ruled_top = plot.at(0., 0., dx, dy);
        let ruled_right = plot.at(plot.cols as f32, 0., dx, dy);
        let ruled_left = plot.at(0., plot.rows as f32, dx, dy);
        // Out, never in, and by less than the gap between beds (X4 = 1rem here).
        assert!(top.1 <= ruled_top.1);
        assert!((0. ..=dx * 0.15 + 0.01).contains(&(right.0 - ruled_right.0)));
        assert!((0. ..=dx * 0.15 + 0.01).contains(&(ruled_left.0 - left.0)));
        assert!(dx * 0.15 < 16. * scale::X4);
        assert!(
            top != ruled_top,
            "a bed that is a perfect rhombus is not a garden"
        );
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
        };
        let faded = fade(0.5, colors, 1.);
        assert_eq!(faded.h, colors.green.h);
        assert!((colors.gray.s..colors.green.s).contains(&faded.s));
    }

    #[test]
    fn opening_the_garden_selects_nothing_until_the_keyboard_asks() {
        let mut view = GardenView::default();
        view.set(Ok(Garden::build(vec![note("a.md")], Vec::new())));
        assert_eq!(view.focus, None);
    }

    #[test]
    fn a_reload_keeps_the_selection_on_its_note() {
        let mut view = GardenView::default();
        view.set(Ok(Garden::build(vec![note("b.md")], Vec::new())));
        view.focus = Some(0);
        view.hover = Some(0);
        // A new note sorts in front of b.md, so b.md's index moves.
        view.set(Ok(Garden::build(
            vec![note("a.md"), note("b.md")],
            Vec::new(),
        )));
        assert_eq!(view.focus, Some(1));
        assert_eq!(view.hover, None);
        // A note that left the vault takes the selection with it.
        view.set(Ok(Garden::build(vec![note("a.md")], Vec::new())));
        assert_eq!(view.focus, None);
    }

    #[test]
    fn small_beds_share_a_shelf_and_their_labels_never_overlap() {
        let notes = ["a", "b", "c"]
            .iter()
            .flat_map(|folder| (0..4).map(move |index| note(&format!("{folder}/n{index}.md"))))
            .collect();
        let garden = Garden::build(notes, Vec::new());
        let layout = Layout::compute(&garden, 1200., 16.);
        assert_eq!(layout.plots.len(), 3);
        // Three 2x2 plots fit one 1200px row: staggered by less than a plot's depth,
        // not stacked.
        let depth = 16. * scale::ISO_DY * 4.;
        assert!(
            layout
                .plots
                .iter()
                .all(|plot| (plot.top_y - layout.plots[0].top_y).abs() < depth)
        );
        for pair in layout.labels.windows(2) {
            assert!(pair[0].x + pair[0].width <= pair[1].x, "labels overlap");
        }
        // At the minimum width they stack instead of clipping.
        let narrow = Layout::compute(&garden, 400., 16.);
        assert!(narrow.plots[1].top_y > narrow.plots[0].top_y);
    }

    #[test]
    fn no_bed_label_lands_on_a_plant() {
        // Each label sits above its own plot's tallest stem, whatever its stagger.
        let notes = (0..30)
            .map(|index| NoteSummary {
                size: 20_000,
                ..note(&format!("big/n{index}.md"))
            })
            .chain((0..3).map(|index| note(&format!("small/n{index}.md"))))
            .collect();
        let garden = Garden::build(notes, Vec::new());
        let layout = Layout::compute(&garden, 1200., 16.);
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
