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
}

impl Default for GardenView {
    fn default() -> Self {
        Self {
            state: GardenLoad::Loading,
            hover: None,
            focus: None,
            layout: Rc::new(RefCell::new(Layout::default())),
            bounds: Rc::new(RefCell::new(None)),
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
    lines: Vec<f32>,
    labels: Vec<(String, f32)>,
    width: f32,
    height: f32,
}

struct Spot {
    index: usize,
    x: f32,
    top: f32,
    base: f32,
}

impl Layout {
    /// Lay out beds and wrapped rows for the current content width.
    fn compute(garden: &Garden, width: f32, rem: f32) -> Self {
        let pad = rem * 1.25;
        let slot = rem * 2.2;
        let label = rem * 1.1;
        let soil = rem * 1.5;
        let gap = rem * 0.9;
        let per_row = (((width - pad * 2.) / slot).floor() as usize).max(1);
        let mut y = rem * 0.75;
        let mut layout = Layout {
            width,
            ..Layout::default()
        };

        for bed in &garden.beds {
            let mut label_y = Some(y);
            for row in 0..bed.len.div_ceil(per_row) {
                if let Some(top) = label_y.take() {
                    layout.labels.push((bed.folder.clone(), top));
                }
                let start = bed.start + row * per_row;
                let end = (start + per_row).min(bed.start + bed.len);
                // A row's ground sits just under its tallest plant, so short
                // folders stay compact instead of reserving the global maximum.
                let tallest = garden.plants[start..end]
                    .iter()
                    .map(|plant| stem_height(plant.size, rem))
                    .fold(0., f32::max);
                let line_y = y + label + tallest;
                layout.lines.push(line_y);
                for (column, index) in (start..end).enumerate() {
                    let height = stem_height(garden.plants[index].size, rem);
                    layout.spots.push(Spot {
                        index,
                        x: pad + slot * 0.5 + column as f32 * slot,
                        top: line_y - height,
                        base: line_y,
                    });
                }
                y = line_y + soil;
            }
            y += gap;
        }
        layout.height = y;
        layout
    }

    fn spot(&self, index: usize) -> Option<&Spot> {
        self.spots.iter().find(|spot| spot.index == index)
    }

    fn hit(&self, x: f32, y: f32, rem: f32) -> Option<usize> {
        self.spots.iter().find_map(|spot| {
            ((x - spot.x).abs() <= rem * 0.9
                && y >= spot.top - rem * 0.4
                && y <= spot.base + rem * 0.3)
                .then_some(spot.index)
        })
    }
}

/// A note's length sets the stem, clamped so one huge note cannot own the bed.
fn stem_height(size: u64, rem: f32) -> f32 {
    let scale = (size as f32 / 400.).clamp(0., 1.);
    rem * (1.5 + scale * 7.)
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
        self.calendar = None;
        self.project_open = None;
        self.pane = SidebarPane::Notes;
        self.showing_view = true;
        self.garden.get_or_insert_with(GardenView::default);
        self.load_garden(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn close_garden(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.garden.take().is_none() {
            return;
        }
        self.showing_view = false;
        self.show_notes(window, cx);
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
            if let Some(view) = &mut self.garden {
                view.state = GardenLoad::Loaded(Rc::new(Garden {
                    plants: Vec::new(),
                    beds: Vec::new(),
                    adjacency: Vec::new(),
                }));
            }
            cx.notify();
            return;
        };
        if let Some(view) = &mut self.garden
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
                if let Some(view) = &mut shell.garden {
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
        let Some(view) = &self.garden else {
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
                centered_message("garden-loading", "Growing the garden…".to_owned(), muted)
                    .into_any_element()
            }
            GardenLoad::Error(error) => {
                centered_message("garden-error", error.clone(), theme.danger_foreground)
                    .into_any_element()
            }
            GardenLoad::Loaded(garden) if garden.plants.is_empty() => centered_hint_message(
                "garden-empty",
                "No plants yet".to_owned(),
                "Notes grow here once the vault has any.".to_owned(),
                muted,
                Vec::new(),
            )
            .into_any_element(),
            GardenLoad::Loaded(garden) => {
                let width = self.content_width(window, rem);
                *view.layout.borrow_mut() = Layout::compute(garden.as_ref(), width, rem);
                let height = view.layout.borrow().height;
                let labels = view.layout.borrow().labels.clone();
                let selected = view.hover.or(view.focus);
                let layout = view.layout.clone();
                let bounds = view.bounds.clone();
                let paint_garden = garden.clone();
                let hover_layout = view.layout.clone();
                let hover_bounds = view.bounds.clone();
                let click_layout = view.layout.clone();
                let click_bounds = view.bounds.clone();

                let mut content = div()
                    .id("garden")
                    .test_support()
                    .relative()
                    .w_full()
                    .h(px(height))
                    .overflow_hidden();
                for (folder, y) in labels {
                    content = content.child(
                        div()
                            .absolute()
                            .left(rems(1.25))
                            .top(px(y))
                            .text_xs()
                            .text_color(muted)
                            .child(folder_label(&folder)),
                    );
                }
                let content = content.child(
                    div()
                        .id("garden-canvas")
                        .absolute()
                        .inset_0()
                        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                            if !*hovered
                                && let Some(view) = &mut this.garden
                                && view.hover.take().is_some()
                            {
                                cx.notify();
                            }
                        }))
                        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                            let hit = garden_hit(&hover_bounds, &hover_layout, event.position, rem);
                            if let Some(view) = &mut this.garden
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
                                let path = this.garden.as_mut().and_then(|view| {
                                    view.focus = Some(hit);
                                    match &view.state {
                                        GardenLoad::Loaded(garden) => {
                                            Some(garden.plants[hit].path.clone())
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
                        ),
                );
                div()
                    .id("garden-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(content)
                    .into_any_element()
            }
        }
    }

    /// Keyboard focus stays in the garden while a plant is selected.
    pub(super) fn garden_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((state, focus)) = self
            .garden
            .as_ref()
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
        if count == 0 || key == "escape" {
            self.close_garden(window, cx);
            return;
        }
        match key {
            "enter" => {
                if let Some(plant) = focus.and_then(|index| garden.plants.get(index)) {
                    let path = plant.path.clone();
                    self.open_vault_note(&path, window, cx);
                }
            }
            "left" | "up" => {
                if let Some(view) = &mut self.garden {
                    view.focus = Some(focus.map_or(count - 1, |index| index.saturating_sub(1)));
                }
                cx.notify();
            }
            "right" | "down" => {
                if let Some(view) = &mut self.garden {
                    view.focus = Some(focus.map_or(0, |index| (index + 1).min(count - 1)));
                }
                cx.notify();
            }
            _ => {}
        }
    }

    /// Name, reference count and last edit for the hovered or focused plant.
    pub(super) fn garden_status(&self) -> Option<Vec<String>> {
        if !self.showing_view {
            return None;
        }
        let view = self.garden.as_ref()?;
        let GardenLoad::Loaded(garden) = &view.state else {
            return Some(vec!["Garden".to_owned()]);
        };
        let selected = view
            .hover
            .or(view.focus)
            .and_then(|index| garden.plants.get(index));
        Some(match selected {
            Some(plant) => vec![
                plant.title.clone(),
                count_label(plant.in_refs, "reference"),
                edited_label(plant.mtime_ns),
            ],
            None => vec![count_label(garden.plants.len(), "plant")],
        })
    }

    /// Content width in px, mirroring the sidebar and rail layout.
    fn content_width(&self, window: &Window, rem: f32) -> f32 {
        let viewport = f32::from(window.viewport_size().width);
        let show_sidebar = self.layout.sidebar && (self.vault.is_some() || self.error.is_some());
        if show_sidebar {
            (viewport - rem * (self.sidebar_width + 2.125)).max(rem * 8.)
        } else {
            viewport
        }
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
            self.focus = Some(self.focus.map_or(0, |index| index.min(count - 1)));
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
        "/".to_owned()
    } else {
        folder.to_owned()
    }
}

fn edited_label(mtime_ns: i64) -> String {
    jiff::Timestamp::from_nanosecond(mtime_ns as i128)
        .ok()
        .map(|time| {
            format!(
                "edited {}",
                time.to_zoned_datetime(jiff::tz::TimeZone::system())
                    .strftime("%Y-%m-%d")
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

    if let Some(selected) = selected
        && let Some(spot) = layout.spot(selected)
    {
        let mut roots = PathBuilder::stroke(px(1.));
        for &neighbour in &garden.adjacency[selected] {
            let Some(other) = layout.spot(neighbour) else {
                continue;
            };
            let sag = spot.base.max(other.base) + rem * 1.1 + oy;
            roots.move_to(point(px(spot.x + ox), px(spot.base + oy)));
            roots.cubic_bezier_to(
                point(px(other.x + ox), px(other.base + oy)),
                point(px(spot.x + ox + (other.x - spot.x) * 0.15), px(sag)),
                point(px(other.x + ox - (other.x - spot.x) * 0.15), px(sag)),
            );
        }
        if let Ok(path) = roots.build() {
            window.paint_path(path, colors.accent.opacity(0.55));
        }
    }

    let mut ground = PathBuilder::stroke(px(1.));
    for line in &layout.lines {
        ground.move_to(point(px(ox + rem * 1.25), px(*line + oy)));
        ground.line_to(point(px(ox + layout.width - rem * 1.25), px(*line + oy)));
    }
    if let Ok(path) = ground.build() {
        window.paint_path(path, colors.border);
    }

    let mut connected = Vec::new();
    if let Some(selected) = selected {
        connected.extend(garden.adjacency[selected].iter().copied());
    }
    for spot in &layout.spots {
        let plant = &garden.plants[spot.index];
        let highlighted = selected.is_none() || selected == Some(spot.index);
        let linked = connected.contains(&spot.index);
        let opacity = if highlighted || linked { 1.0 } else { 0.22 };
        let color = plant_color(plant, now, colors).opacity(opacity);
        let lean = (jitter(plant.seed, 0) - 0.5) * rem * 0.5;
        let top_y = spot.top;
        let top_x = spot.x + lean;

        let mut stem = PathBuilder::stroke(px(1.));
        stem.move_to(point(px(spot.x + ox), px(spot.base + oy)));
        stem.curve_to(
            point(px(top_x + ox), px(top_y + oy)),
            point(
                px(spot.x + ox + lean * 0.4),
                px((spot.base + top_y) * 0.5 + oy),
            ),
        );
        let stem_color = if selected == Some(spot.index) {
            colors.accent
        } else {
            color
        };
        if let Ok(path) = stem.build() {
            window.paint_path(path, stem_color);
        }

        let leaves = plant.in_refs.min(12);
        let mut leaf_path = PathBuilder::fill();
        for leaf in 0..leaves {
            let t = (leaf + 1) as f32 / (leaves + 1) as f32;
            let attach_x = spot.x + lean * t;
            let attach_y = spot.base - (spot.base - top_y) * t;
            let side = if jitter(plant.seed, leaf as u32 + 1) > 0.5 {
                1.
            } else {
                -1.
            };
            let length = rem * (0.35 + jitter(plant.seed, leaf as u32 + 9) * 0.25);
            let tip_x = attach_x + side * length;
            let tip_y = attach_y - length * 0.9;
            leaf_path.add_polygon(
                &[
                    point(px(attach_x + ox), px(attach_y + oy - rem * 0.06)),
                    point(px(tip_x + ox), px(tip_y + oy)),
                    point(px(attach_x + ox), px(attach_y + oy + rem * 0.06)),
                ],
                true,
            );
        }
        let flower = rem * (0.1 + jitter(plant.seed, 24) * 0.08);
        leaf_path.add_polygon(
            &[
                point(px(top_x + ox), px(top_y + oy - flower)),
                point(px(top_x + ox + flower), px(top_y + oy)),
                point(px(top_x + ox), px(top_y + oy + flower)),
                point(px(top_x + ox - flower), px(top_y + oy)),
            ],
            true,
        );
        if let Ok(path) = leaf_path.build() {
            window.paint_path(path, color);
        }
    }
}

fn plant_color(plant: &Plant, now: i64, colors: PlantColors) -> Hsla {
    let age = (now - plant.mtime_ns).max(0) as f32 / (30. * 86_400. * 1e9);
    let t = age.clamp(0., 1.);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Hsla {
        h: mix(colors.green.h, colors.gray.h),
        s: mix(colors.green.s, colors.gray.s),
        l: mix(colors.green.l, colors.gray.l),
        a: 1.,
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
}
