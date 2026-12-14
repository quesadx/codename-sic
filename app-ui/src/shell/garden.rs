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
            let mut seed_bytes = [0u8; 8];
            seed_bytes.copy_from_slice(&blake3::hash(note.path.as_bytes()).as_bytes()[..8]);
            folders.entry(folder).or_default().push(Plant {
                in_refs: in_refs.get(note.path.as_str()).copied().unwrap_or(0),
                path: note.path,
                title: note.title,
                name,
                size: note.size,
                mtime_ns: note.mtime_ns,
                created: note.created,
                seed: u64::from_le_bytes(seed_bytes),
            });
        }

        let mut plants = Vec::new();
        let mut beds = Vec::new();
        for (folder, mut bed) in folders {
            bed.sort_by(plant_order);
            let start = plants.len();
            let len = bed.len();
            plants.extend(bed);
            beds.push(Bed { folder, start, len });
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
    spots: Vec<Spot>,
    plots: Vec<Plot>,
    /// Positions into `spots`, back rows first so front plants paint over back ones.
    paint_order: Vec<usize>,
    labels: Vec<(String, f32)>,
    width: f32,
    height: f32,
}

struct Spot {
    index: usize,
    x: f32,
    top: f32,
    base: f32,
    slot: f32,
    col: usize,
    row: usize,
    plot: usize,
}

/// One folder bed as a rhombus slab: `top_x/top_y` is its top corner, and the
/// other corners follow from `cols`/`rows` at the ISO pitch.
struct Plot {
    top_x: f32,
    top_y: f32,
    cols: usize,
    rows: usize,
}

impl Layout {
    /// Lay out folder plots for the current content width: each bed is a
    /// squarish grid in plot coordinates, projected 2:1, wrapping into stacked
    /// plots when one bed outgrows the width budget.
    ///
    /// shortcut: plots are recomputed from the loaded garden on every render, upgrade when a profiled 1,000-note vault shows layout cost on the frame path.
    fn compute(garden: &Garden, width: f32, rem: f32) -> Self {
        let pad = rem * scale::X5;
        let dx = rem * scale::ISO_DX;
        let dy = rem * scale::ISO_DY;
        let bed_label = rem * scale::X6;
        let skirt = rem * scale::X2;
        let gap = rem * scale::X5;
        let available = (width - pad * 2.).max(dx);
        // A plot is `(cols + rows) * DX` wide, so the budget is on that sum.
        let max_sum = ((available / dx).floor() as usize).max(1);
        // One dashboard inset above the first bed label, on the size scale.
        let mut y = rem * scale::X6;
        let mut layout = Layout {
            width,
            ..Layout::default()
        };

        for bed in &garden.beds {
            if bed.len == 0 {
                continue;
            }
            let cols = ((bed.len as f32).sqrt().ceil() as usize)
                .min(max_sum.saturating_sub(1))
                .max(1);
            let rows_per_chunk = max_sum.saturating_sub(cols).max(1);
            let capacity = cols * rows_per_chunk;
            layout
                .labels
                .push((format!("{} - {}", folder_label(&bed.folder), bed.len), y));
            y += bed_label;
            let mut offset = 0;
            while offset < bed.len {
                let count = capacity.min(bed.len - offset);
                let cols_used = cols.min(count).max(1);
                let rows_used = count.div_ceil(cols_used);
                let start = bed.start + offset;
                let tallest = garden.plants[start..start + count]
                    .iter()
                    .map(|plant| stem_height(plant.size, rem))
                    .fold(0., f32::max);
                // Centre the plot; the stem of the back plant rises `tallest`
                // above the top corner, so that much headroom is reserved.
                let top_x = pad
                    + rows_used as f32 * dx
                    + ((available - (cols_used + rows_used) as f32 * dx) / 2.).max(0.);
                let top_y = y + tallest;
                let plot = layout.plots.len();
                layout.plots.push(Plot {
                    top_x,
                    top_y,
                    cols: cols_used,
                    rows: rows_used,
                });
                for (k, index) in (start..start + count).enumerate() {
                    let (col, row) = (k % cols_used, k / cols_used);
                    let height = stem_height(garden.plants[index].size, rem);
                    let base_x = top_x + (col as f32 - row as f32) * dx;
                    let base_y = top_y + (col + row + 1) as f32 * dy;
                    layout.spots.push(Spot {
                        index,
                        x: base_x,
                        top: base_y - height,
                        base: base_y,
                        slot: dx,
                        col,
                        row,
                        plot,
                    });
                }
                y = top_y + (cols_used + rows_used) as f32 * dy + skirt + gap;
                offset += count;
            }
        }
        let mut paint_order: Vec<usize> = (0..layout.spots.len()).collect();
        paint_order.sort_by_key(|&position| {
            let spot = &layout.spots[position];
            (spot.plot, spot.col + spot.row, spot.row)
        });
        layout.paint_order = paint_order;
        layout.height = y;
        layout
    }

    fn spot(&self, index: usize) -> Option<&Spot> {
        self.spots.iter().find(|spot| spot.index == index)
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
        let (hx, hy) = (here.x, here.base);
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
                let (dx, dy) = (spot.x - hx, spot.base - hy);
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

    /// Front-most plant under the point: its nameplate, its tile diamond or its
    /// stem column.
    fn hit(&self, x: f32, y: f32, rem: f32) -> Option<usize> {
        let dy = rem * scale::ISO_DY;
        self.paint_order.iter().rev().find_map(|&position| {
            let spot = &self.spots[position];
            let dx = x - spot.x;
            let below = y - spot.base;
            let plate = (spot.slot - rem * scale::X2) / 2.;
            ((dx.abs() / spot.slot + below.abs() / dy <= 1.)
                || (dx.abs() <= plate && below >= rem * scale::X2 && below <= rem * 1.6)
                || (dx.abs() <= rem * 0.4 && y >= spot.top - rem * 0.4 && y <= spot.base))
                .then_some(spot.index)
        })
    }
}

/// A note's length sets the stem on a log scale, so a 200-byte note and a
/// 10 KB note are visibly different without one huge file owning the bed.
fn stem_height(size: u64, rem: f32) -> f32 {
    let growth = ((size as f32).ln_1p() / (16. * 1024f32).ln_1p()).clamp(0., 1.);
    // Capped at X16 so a tall plant cannot swallow the row behind it.
    rem * (scale::X5 + growth * (scale::X16 - scale::X5))
}

/// Deterministic 0..1 variation from the path hash, so plants keep their shape.
fn jitter(seed: u64, lane: u32) -> f32 {
    ((seed >> (lane % 32)) & 0xff) as f32 / 255.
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
                view.state = GardenLoad::Loaded(Rc::new(Garden {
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
                    view.state = match result {
                        Ok(garden) => GardenLoad::Loaded(Rc::new(garden)),
                        Err(error) => GardenLoad::Error(error),
                    };
                    view.clamp();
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

                let mut content = div()
                    .id("garden")
                    .test_support()
                    .relative()
                    .w_full()
                    .h(px(height))
                    .overflow_hidden()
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
                            if let Some(path) = path {
                                this.open_vault_note(&path, window, cx);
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
                    for (folder, y) in &layout.labels {
                        content = content.child(
                            div()
                                .absolute()
                                .left(rems(scale::X5))
                                .top(px(*y))
                                .max_w(px((layout.width - rem * scale::X10).max(rem * scale::X16)))
                                .truncate()
                                .text_xs()
                                .text_color(muted)
                                .child(folder.clone()),
                        );
                    }
                    for spot in &layout.spots {
                        let plant = &garden.plants[spot.index];
                        let is_selected = selected == Some(spot.index);
                        let is_linked = selected
                            .is_some_and(|index| garden.adjacency[index].contains(&spot.index));
                        let color = if is_selected || is_linked {
                            foreground
                        } else {
                            muted
                        };
                        let plate_width = spot.slot - rem * 0.5;
                        content = content.child(
                            div()
                                .absolute()
                                .left(px(spot.x - plate_width * 0.5))
                                .top(px(spot.base + rem * scale::X2))
                                .w(px(plate_width))
                                .truncate()
                                .text_center()
                                .text_xs()
                                // The fill is invisible over the pane; it masks the
                                // roots so a selected plant's roots pass under its name.
                                .bg(theme.background)
                                .text_color(color)
                                .child(plant.title.clone()),
                        );
                    }
                }
                div()
                    .id("garden-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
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
    fn clamp(&mut self) {
        let count = match &self.state {
            GardenLoad::Loaded(garden) => garden.plants.len(),
            _ => 0,
        };
        if count == 0 {
            self.hover = None;
            self.focus = None;
        } else {
            self.hover = self.hover.filter(|index| *index < count);
            self.focus = self.focus.map(|index| index.min(count - 1));
        }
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
    for plot in &layout.plots {
        let (tx, ty) = (plot.top_x, plot.top_y);
        let top = (tx, ty);
        let right = (tx + plot.cols as f32 * dx, ty + plot.cols as f32 * dy);
        let bottom = (
            tx + (plot.cols as f32 - plot.rows as f32) * dx,
            ty + (plot.cols + plot.rows) as f32 * dy,
        );
        let left = (tx - plot.rows as f32 * dx, ty + plot.rows as f32 * dy);
        let corners = [top, right, bottom, left];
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

    let mut connected = Vec::new();
    if let Some(selected) = selected {
        connected.extend(garden.adjacency[selected].iter().copied());
    }
    // Batched by quantized age bucket (x dimmed), so the paint-call count is a
    // property of the code, not of the vault size. The selected plant is kept
    // apart and painted last, in the accent.
    let mut stems: BTreeMap<usize, PathBuilder> = BTreeMap::new();
    let mut leaves: BTreeMap<usize, PathBuilder> = BTreeMap::new();
    let mut selected_stem = PathBuilder::stroke(px(scale::HAIRLINE_PX));
    let mut selected_leaves = PathBuilder::fill();
    for &position in &layout.paint_order {
        let spot = &layout.spots[position];
        let plant = &garden.plants[spot.index];
        let is_selected = selected == Some(spot.index);
        let dimmed = selected.is_some() && !is_selected && !connected.contains(&spot.index);
        let bucket = age_bucket(plant, now) * 2 + dimmed as usize;
        let stem = if is_selected {
            &mut selected_stem
        } else {
            stems
                .entry(bucket)
                .or_insert_with(|| PathBuilder::stroke(px(scale::HAIRLINE_PX)))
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
            let spacing = height / (leaf_count + 1) as f32;
            let length = (spacing * 0.9).clamp(rem * 0.15, rem * 0.8)
                * (0.85 + jitter(plant.seed, leaf as u32 + 9) * 0.2);
            let width = (length * 0.24).clamp(rem * 0.07, rem * 0.12);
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
        leaf_path.add_polygon(
            &[
                p(top_x, top_y - flower),
                p(top_x + flower, top_y),
                p(top_x, top_y + flower),
                p(top_x - flower, top_y),
            ],
            true,
        );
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
        assert_eq!(layout.labels[0].0, "Vault root - 5");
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
    fn the_name_and_tile_under_a_plant_are_part_of_its_target() {
        let garden = Garden::build(vec![note("a.md"), note("b.md")], Vec::new());
        let layout = Layout::compute(&garden, 800., 14.);
        let (back, front) = (&layout.spots[0], &layout.spots[1]);
        // The front plant's base sits on the shared edge of both diamonds; the
        // front-most plant wins.
        assert_eq!(layout.hit(front.x, front.base, 14.), Some(1));
        assert_eq!(
            layout.hit((back.x + front.x) / 2., (back.base + front.base) / 2., 14.),
            Some(1)
        );
        // The nameplate under the base is part of the target, below it is not.
        assert_eq!(layout.hit(back.x, back.base + 14., 14.), Some(0));
        assert_eq!(layout.hit(back.x, back.base + 40., 14.), None);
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
        let garden = Garden::build(vec![note("a.md")], Vec::new());
        let mut view = GardenView {
            state: GardenLoad::Loaded(Rc::new(garden)),
            ..GardenView::default()
        };
        view.clamp();
        assert_eq!(view.focus, None);
    }
}
