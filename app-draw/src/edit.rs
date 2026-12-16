//! The editing state machine. `app-ui` turns window events into calls on [`Editor`]
//! (pointer positions in screen pixels, keys by name) and paints what it exposes;
//! everything that decides what an interaction *means* lives here, where it can be
//! tested without a window.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::clipboard;
use crate::doc::Doc;
use crate::geom::{Pt, Rect, rotate_point, round2, simplify};
use crate::model::{
    ArrowHead, ArrowType, Dash, Element, Elements, FillStyle, FontFamily, Id, Kind, Scene,
    TextAlign,
};

mod tidy;
pub use tidy::{Align, Guide, Stencil};

/// Pointer slop for picking, in screen pixels.
const HIT_SLOP_PX: f32 = 6.0;
/// How close to a handle counts as on it, in screen pixels.
const HANDLE_PX: f32 = 9.0;
/// Distance of the rotation grip above the box, in screen pixels.
const ROTATE_HANDLE_PX: f32 = 28.0;
/// Movement under this is a click, in screen pixels.
const DRAG_PX: f32 = 3.0;
const MIN_ZOOM: f32 = 0.005;
const MAX_ZOOM: f32 = 16.0;
/// A box smaller than this on both sides, in screen pixels, was a click.
const MIN_BOX_PX: f32 = 6.0;
/// Size of the box a click with a shape tool makes.
const CLICK_BOX: (f32, f32) = (140.0, 90.0);
/// The smallest a box can be resized to, in scene units.
const MIN_SIZE: f32 = 4.0;
const DUPLICATE_OFFSET: f32 = 16.0;
/// Grid snap step, in scene units.
pub const GRID: f32 = 20.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Rect,
    Ellipse,
    Diamond,
    Line,
    Arrow,
    Pen,
    Text,
    Hand,
    Eraser,
}

/// What new shapes look like, and what the properties panel edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub color: u8,
    pub size: u8,
    pub fill: bool,
    /// New and selected rectangles get rounded corners.
    pub round: bool,
    pub bg: Option<u8>,
    pub dash: Dash,
    /// 0-100 in steps of 10.
    pub opacity: u8,
    pub fill_style: Option<FillStyle>,
    pub head_start: Option<ArrowHead>,
    pub head_end: Option<ArrowHead>,
    pub arrow_type: ArrowType,
    pub font_family: Option<FontFamily>,
    pub text_align: Option<TextAlign>,
    pub text_size: Option<u8>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            color: 0,
            size: 1,
            fill: false,
            round: false,
            bg: None,
            dash: Dash::Solid,
            opacity: 100,
            fill_style: None,
            head_start: None,
            head_end: None,
            arrow_type: ArrowType::Straight,
            font_family: None,
            text_align: None,
            text_size: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Mods {
    pub shift: bool,
    /// Ctrl, or Cmd on macOS.
    pub ctrl: bool,
    /// Alt/Option: duplicate while dragging.
    pub alt: bool,
}

/// Where the page sits in the window: `origin` is the scene point at the window's
/// top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub origin: Pt,
    pub zoom: f32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            origin: Pt::default(),
            zoom: 1.0,
        }
    }
}

impl View {
    pub fn to_scene(&self, screen: Pt) -> Pt {
        Pt::new(
            self.origin.x + screen.x / self.zoom,
            self.origin.y + screen.y / self.zoom,
        )
    }

    pub fn to_screen(&self, scene: Pt) -> Pt {
        Pt::new(
            (scene.x - self.origin.x) * self.zoom,
            (scene.y - self.origin.y) * self.zoom,
        )
    }
}

/// Something the window has to do on the editor's behalf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Show a text input for this element, then call [`Editor::finish_text`] or
    /// [`Editor::cancel_text`]. A gesture is open until one of them runs.
    EditText(Id),
    /// Fit the page to the window (the window knows its own size).
    Fit,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ZoomSelection,
}

/// The outcome of [`Editor::key`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyed {
    Ignored,
    Handled,
    Request(Request),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
    /// A vertex of a line or arrow.
    Point(usize),
    /// The bend handle of a curved arrow.
    Bend,
    /// The rotation grip above the box.
    Rotate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Default,
    Crosshair,
    Text,
    Move,
    Grab,
    Resize(Handle),
}

enum Drag {
    Idle,
    Create {
        id: Id,
        start: Pt,
    },
    Pen {
        id: Id,
    },
    Move {
        start: Pt,
        start_screen: Pt,
        /// The selection's box when the drag began, for snapping.
        start_box: Rect,
        orig: Vec<(usize, Arc<Element>)>,
        moved: bool,
        clicked: Id,
        /// Shift-click on a selected element: drop it from the selection on release.
        toggle_off: bool,
        /// Plain click on one of several selected: keep only it on release.
        collapse: bool,
        /// Alt was held: duplicate before moving.
        duplicate: bool,
    },
    Resize {
        handle: Handle,
        start_box: Rect,
        orig: Vec<(usize, Arc<Element>)>,
    },
    Endpoint {
        index: usize,
        element: usize,
    },
    Marquee {
        start: Pt,
        base: BTreeSet<Id>,
    },
    Pan {
        last: Pt,
    },
    Erase {
        last: Pt,
    },
    Bend {
        element: usize,
    },
    Polyline {
        id: Id,
        preview: bool,
    },
    Rotate {
        centre: Pt,
        start: f32,
        orig: Vec<(usize, Arc<Element>)>,
    },
}

pub struct Editor {
    pub doc: Doc,
    pub tool: Tool,
    pub style: Style,
    pub selection: BTreeSet<Id>,
    pub view: View,
    /// The rubber band being dragged, in scene units.
    pub marquee: Option<Rect>,
    /// Alignment lines to paint while a drag is snapped to other elements.
    pub guides: Vec<Guide>,
    /// Elements the eraser is passing over, highlighted until the release.
    pub erasing: BTreeSet<Id>,
    drag: Drag,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new(Scene::new())
    }
}

impl Editor {
    pub fn new(scene: Scene) -> Self {
        Self {
            doc: Doc::new(scene),
            tool: Tool::Select,
            style: Style::default(),
            selection: BTreeSet::new(),
            view: View::default(),
            marquee: None,
            guides: Vec::new(),
            erasing: BTreeSet::new(),
            drag: Drag::Idle,
        }
    }

    pub fn scene(&self) -> &Scene {
        &self.doc.scene
    }

    /// An edit gesture is under way (a changing drag or an open text box): do not save
    /// yet. Panning and the selection marquee do not change the drawing.
    pub fn busy(&self) -> bool {
        self.doc.is_open()
            || !matches!(
                self.drag,
                Drag::Idle | Drag::Pan { .. } | Drag::Marquee { .. }
            )
    }

    /// A pointer drag is under way: the window should deliver the release.
    pub fn dragging(&self) -> bool {
        !matches!(self.drag, Drag::Idle)
    }

    fn tol(&self) -> f32 {
        HIT_SLOP_PX / self.view.zoom
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.cancel_gesture();
        self.erasing.clear();
        self.tool = tool;
        if tool != Tool::Select {
            self.selection.clear();
        }
    }

    // ---- view ---------------------------------------------------------------

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.view.origin.x -= dx / self.view.zoom;
        self.view.origin.y -= dy / self.view.zoom;
    }

    /// Zoom by `factor`, keeping the scene point under `screen` where it is.
    pub fn zoom_at(&mut self, screen: Pt, factor: f32) {
        let anchor = self.view.to_scene(screen);
        self.view.zoom = (self.view.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.view.origin = Pt::new(
            anchor.x - screen.x / self.view.zoom,
            anchor.y - screen.y / self.view.zoom,
        );
    }

    /// Centre the whole page in a window of `size` pixels, at a zoom that shows it all
    /// (never magnified past 2x).
    pub fn fit(&mut self, size: Pt) {
        let Some(b) = self.doc.scene.bounds().filter(|b| b.w > 0.0 || b.h > 0.0) else {
            self.view = View::default();
            return;
        };
        let pad = 40.0;
        let zx = (size.x - 2.0 * pad) / b.w.max(1.0);
        let zy = (size.y - 2.0 * pad) / b.h.max(1.0);
        let zoom = zx.min(zy).clamp(MIN_ZOOM, 2.0);
        let c = b.center();
        self.view = View {
            zoom,
            origin: Pt::new(c.x - size.x / (2.0 * zoom), c.y - size.y / (2.0 * zoom)),
        };
    }

    // ---- selection geometry -------------------------------------------------

    /// The box around the selection, in scene units.
    pub fn selection_bounds(&self) -> Option<Rect> {
        selection_bounds_in(&self.doc.scene, &self.selection)
    }

    /// The resize handles to paint and hit, in scene units.
    pub fn handles(&self) -> Vec<(Handle, Pt)> {
        if self.tool != Tool::Select || self.selection.is_empty() {
            return Vec::new();
        }
        let mut chosen = self
            .doc
            .scene
            .elements
            .iter()
            .filter(|e| self.selection.contains(&e.id));
        let zoom = self.view.zoom.max(0.0001);
        if let (Some(only), None) = (chosen.next(), chosen.next()) {
            match only.kind {
                // A line is reshaped by its ends.
                Kind::Line | Kind::Arrow => {
                    let last = only.pts.len().saturating_sub(1);
                    let mut out: Vec<(Handle, Pt)> = [0, last]
                        .into_iter()
                        .filter_map(|i| only.pts.get(i).map(|p| (Handle::Point(i), *p)))
                        .collect();
                    if only.kind == Kind::Arrow
                        && only.arrow_type == ArrowType::Curved
                        && let Some(ctrl) = only.curved_control()
                    {
                        out.push((Handle::Bend, ctrl));
                    }
                    return out;
                }
                Kind::Text => {
                    let b = only.local_bounds();
                    let c = b.center();
                    let top = Pt::new(c.x, b.y - ROTATE_HANDLE_PX / zoom);
                    return vec![(Handle::Rotate, rotate_point(top, c, only.angle))];
                }
                Kind::Rect | Kind::Ellipse | Kind::Diamond => {
                    let b = only.local_bounds();
                    let c = b.center();
                    let local = [
                        (Handle::NW, Pt::new(b.x, b.y)),
                        (Handle::N, Pt::new(c.x, b.y)),
                        (Handle::NE, Pt::new(b.right(), b.y)),
                        (Handle::E, Pt::new(b.right(), c.y)),
                        (Handle::SE, Pt::new(b.right(), b.bottom())),
                        (Handle::S, Pt::new(c.x, b.bottom())),
                        (Handle::SW, Pt::new(b.x, b.bottom())),
                        (Handle::W, Pt::new(b.x, c.y)),
                        (Handle::Rotate, Pt::new(c.x, b.y - ROTATE_HANDLE_PX / zoom)),
                    ];
                    return local
                        .into_iter()
                        .map(|(handle, p)| (handle, rotate_point(p, c, only.angle)))
                        .collect();
                }
                _ => {}
            }
        }
        let Some(b) = self.selection_bounds() else {
            return Vec::new();
        };
        let c = b.center();
        vec![
            (Handle::NW, Pt::new(b.x, b.y)),
            (Handle::N, Pt::new(c.x, b.y)),
            (Handle::NE, Pt::new(b.right(), b.y)),
            (Handle::E, Pt::new(b.right(), c.y)),
            (Handle::SE, Pt::new(b.right(), b.bottom())),
            (Handle::S, Pt::new(c.x, b.bottom())),
            (Handle::SW, Pt::new(b.x, b.bottom())),
            (Handle::W, Pt::new(b.x, c.y)),
            (Handle::Rotate, Pt::new(c.x, b.y - ROTATE_HANDLE_PX / zoom)),
        ]
    }

    fn handle_at(&self, p: Pt) -> Option<Handle> {
        let reach = HANDLE_PX / self.view.zoom;
        self.handles()
            .into_iter()
            .find(|(_, at)| at.dist(p) <= reach)
            .map(|(handle, _)| handle)
    }

    pub fn hover(&self, screen: Pt) -> Cursor {
        match self.tool {
            Tool::Select => {
                let p = self.view.to_scene(screen);
                if let Some(handle) = self.handle_at(p) {
                    Cursor::Resize(handle)
                } else if self.doc.scene.hit(p, self.tol()).is_some() {
                    Cursor::Move
                } else {
                    Cursor::Default
                }
            }
            Tool::Text => Cursor::Text,
            Tool::Hand => Cursor::Grab,
            Tool::Eraser => Cursor::Crosshair,
            _ => Cursor::Crosshair,
        }
    }

    // ---- pointer ------------------------------------------------------------

    /// Middle button, or space held: drag the page.
    pub fn pan_start(&mut self, screen: Pt) {
        self.cancel_gesture();
        self.drag = Drag::Pan { last: screen };
    }

    pub fn pointer_down(&mut self, screen: Pt, mods: Mods, clicks: u32) -> Option<Request> {
        let raw = self.view.to_scene(screen);
        let p = if self.doc.scene.grid
            && matches!(
                self.tool,
                Tool::Rect
                    | Tool::Ellipse
                    | Tool::Diamond
                    | Tool::Line
                    | Tool::Arrow
                    | Tool::Pen
                    | Tool::Text
            ) {
            Pt::new((raw.x / GRID).round() * GRID, (raw.y / GRID).round() * GRID)
        } else {
            raw
        };
        if let Drag::Polyline { id, preview } = self.drag {
            if clicks >= 2 {
                self.finish_polyline();
                return None;
            }
            let point = if self.doc.scene.grid {
                Pt::new((p.x / GRID).round() * GRID, (p.y / GRID).round() * GRID)
            } else {
                p
            };
            self.update(id, |e| {
                if preview {
                    if let Some(last) = e.pts.last_mut() {
                        *last = point;
                    }
                } else if e.pts.last().is_none_or(|l| l.dist(point) >= 0.5) {
                    e.pts.push(point);
                }
            });
            self.drag = Drag::Polyline { id, preview: false };
            return None;
        }
        match self.tool {
            Tool::Select => self.down_select(p, screen, mods, clicks),
            Tool::Text => Some(self.begin_text(p)),
            Tool::Pen => {
                self.doc.begin();
                let id = self.add(Kind::Path, |e| e.pts = vec![p]);
                self.drag = Drag::Pen { id };
                None
            }
            Tool::Line | Tool::Arrow => {
                self.doc.begin();
                let kind = if self.tool == Tool::Line {
                    Kind::Line
                } else {
                    Kind::Arrow
                };
                let from = (kind == Kind::Arrow).then(|| self.bind_target(p)).flatten();
                let id = self.add(kind, |e| {
                    e.pts = vec![p, p];
                    e.from = from;
                });
                self.drag = Drag::Create { id, start: p };
                None
            }
            Tool::Rect | Tool::Ellipse | Tool::Diamond => {
                self.doc.begin();
                let kind = match self.tool {
                    Tool::Rect => Kind::Rect,
                    Tool::Ellipse => Kind::Ellipse,
                    _ => Kind::Diamond,
                };
                let id = self.add(kind, |e| {
                    e.x = p.x;
                    e.y = p.y;
                });
                self.drag = Drag::Create { id, start: p };
                None
            }
            Tool::Hand => {
                self.pan_start(screen);
                None
            }
            Tool::Eraser => {
                self.doc.begin();
                self.erasing.clear();
                if let Some(id) = self.doc.scene.hit(p, self.tol()) {
                    self.erasing.insert(id);
                }
                self.drag = Drag::Erase { last: p };
                None
            }
        }
    }

    fn down_select(&mut self, p: Pt, screen: Pt, mods: Mods, clicks: u32) -> Option<Request> {
        if let Some(handle) = self.handle_at(p) {
            return self.start_handle(handle, p);
        }
        match self.doc.scene.hit(p, self.tol()) {
            Some(id) => {
                let editable =
                    self.doc.scene.get(id).is_some_and(|e| {
                        e.kind == Kind::Text || e.is_boxy() || e.kind == Kind::Arrow
                    });
                if clicks >= 2 && editable {
                    self.selection = BTreeSet::from([id]);
                    self.doc.begin();
                    return Some(Request::EditText(id));
                }
                let already = self.selection.contains(&id);
                if mods.shift {
                    if !already {
                        self.selection.insert(id);
                    }
                } else if !already {
                    self.selection = BTreeSet::from([id]);
                }
                self.expand_groups();
                let start_box = self.selection_bounds().unwrap_or_default();
                let orig = self.selected_with_index();
                self.drag = Drag::Move {
                    start: p,
                    start_screen: screen,
                    start_box,
                    orig,
                    moved: false,
                    clicked: id,
                    toggle_off: mods.shift && already,
                    collapse: !mods.shift && already && self.selection.len() > 1,
                    duplicate: mods.alt,
                };
                None
            }
            None if clicks >= 2 => Some(self.begin_text(p)),
            None => {
                if !mods.shift {
                    self.selection.clear();
                }
                self.drag = Drag::Marquee {
                    start: p,
                    base: self.selection.clone(),
                };
                self.marquee = Some(Rect::new(p.x, p.y, 0.0, 0.0));
                None
            }
        }
    }

    fn start_handle(&mut self, handle: Handle, at: Pt) -> Option<Request> {
        match handle {
            Handle::Rotate => {
                let centre = self.selection_bounds()?.center();
                let start = (at.y - centre.y).atan2(at.x - centre.x);
                let orig = self.selected_with_index();
                self.doc.begin();
                self.drag = Drag::Rotate {
                    centre,
                    start,
                    orig,
                };
            }
            Handle::Bend => {
                let element = self.doc.scene.elements.iter().position(|e| {
                    self.selection.contains(&e.id)
                        && e.kind == Kind::Arrow
                        && e.arrow_type == ArrowType::Curved
                })?;
                self.doc.begin();
                self.drag = Drag::Bend { element };
            }
            Handle::Point(index) => {
                let element = self
                    .doc
                    .scene
                    .elements
                    .iter()
                    .position(|e| self.selection.contains(&e.id))?;
                self.doc.begin();
                // The end being dragged comes off its shape; it may land on another.
                let arrow = Arc::make_mut(&mut self.doc.scene.elements[element]);
                if index == 0 {
                    arrow.from = None;
                } else {
                    arrow.to = None;
                }
                self.drag = Drag::Endpoint { index, element };
            }
            handle => {
                let orig = self.selected_with_index();
                let rotated = orig.len() == 1 && orig[0].1.is_boxy() && orig[0].1.rotates();
                let start_box = if rotated {
                    orig[0].1.local_bounds()
                } else {
                    self.selection_bounds()?
                };
                self.doc.begin();
                self.drag = Drag::Resize {
                    handle,
                    start_box,
                    orig,
                };
            }
        }
        None
    }

    fn selected_with_index(&self) -> Vec<(usize, Arc<Element>)> {
        selected_with_index_in(&self.doc.scene, &self.selection)
    }

    /// Returns whether anything on screen changed.
    pub fn pointer_move(&mut self, screen: Pt, mods: Mods) -> bool {
        let p = self.view.to_scene(screen);
        let zoom = self.view.zoom;
        if let Drag::Polyline { id, preview } = &self.drag {
            let (id, was_preview) = (*id, *preview);
            let point = if self.doc.scene.grid {
                Pt::new((p.x / GRID).round() * GRID, (p.y / GRID).round() * GRID)
            } else {
                p
            };
            self.update(id, |e| {
                if was_preview {
                    if let Some(last) = e.pts.last_mut() {
                        *last = point;
                    }
                } else {
                    e.pts.push(point);
                }
            });
            self.drag = Drag::Polyline { id, preview: true };
            return true;
        }
        match &mut self.drag {
            Drag::Idle => false,
            Drag::Polyline { .. } => false,
            Drag::Pan { last } => {
                let (dx, dy) = (screen.x - last.x, screen.y - last.y);
                *last = screen;
                self.pan(dx, dy);
                true
            }
            Drag::Bend { element } => {
                let index = *element;
                let point = if self.doc.scene.grid {
                    Pt::new((p.x / GRID).round() * GRID, (p.y / GRID).round() * GRID)
                } else {
                    p
                };
                if let Some(e) = self.doc.scene.elements.get_mut(index) {
                    Arc::make_mut(e).bend = Some(point);
                }
                true
            }
            Drag::Rotate {
                centre,
                start,
                orig,
            } => {
                let (centre, start, orig) = (*centre, *start, orig.clone());
                let mut delta = (p.y - centre.y).atan2(p.x - centre.x) - start;
                if mods.shift {
                    let step = 15.0_f32.to_radians();
                    delta = (delta / step).round() * step;
                }
                for (index, original) in orig {
                    let rotated = rotate_element_about(&original, centre, delta);
                    self.doc.scene.elements[index] = Arc::new(rotated);
                }
                reflow(&mut self.doc.scene);
                true
            }
            Drag::Erase { last } => {
                let from = *last;
                *last = p;
                self.erase_segment(from, p);
                true
            }
            Drag::Create { id, start } => {
                let (id, start) = (*id, *start);
                let p = if mods.shift {
                    p
                } else {
                    self.snap_point(p, true, true, &BTreeSet::from([id]), !mods.ctrl)
                };
                self.update(id, |e| match e.kind {
                    Kind::Line | Kind::Arrow => {
                        let end = if mods.shift { snap_angle(start, p) } else { p };
                        e.pts = vec![start, end];
                    }
                    _ => {
                        let corner = if mods.shift {
                            square_corner(start, p)
                        } else {
                            p
                        };
                        let r = Rect::from_corners(start, corner);
                        (e.x, e.y, e.w, e.h) = (r.x, r.y, r.w, r.h);
                    }
                });
                true
            }
            Drag::Pen { id } => {
                let id = *id;
                let gap = 1.5 / zoom;
                self.update(id, |e| {
                    if e.pts.last().is_none_or(|last| last.dist(p) >= gap) {
                        e.pts.push(p);
                    }
                });
                true
            }
            Drag::Move {
                start,
                start_screen,
                start_box,
                orig,
                moved,
                duplicate,
                ..
            } => {
                if !*moved && start_screen.dist(screen) < DRAG_PX {
                    return false;
                }
                let first = !*moved;
                *moved = true;
                if first {
                    // Checkpoint with the scene exactly as it was before the drag.
                    self.doc.begin();
                    if *duplicate {
                        let copies = duplicate_in_scene(&mut self.doc.scene, &self.selection, 0.0);
                        self.selection = copies;
                        *orig = selected_with_index_in(&self.doc.scene, &self.selection);
                        if let Some(new_box) = selection_bounds_in(&self.doc.scene, &self.selection)
                        {
                            *start_box = new_box;
                        }
                        *duplicate = false;
                    }
                }
                let (dx, dy) = (p.x - start.x, p.y - start.y);
                let (orig, start_box) = (orig.clone(), *start_box);
                let (dx, dy) = self.snap_move(start_box, dx, dy, !mods.ctrl);
                for (index, original) in orig {
                    self.doc.scene.elements[index] = Arc::new(original.translated(dx, dy));
                }
                // The originals still carry their bindings, so this runs on every move.
                detach(&mut self.doc.scene, &self.selection);
                reflow(&mut self.doc.scene);
                true
            }
            Drag::Resize {
                handle,
                start_box,
                orig,
            } => {
                let (handle, start_box, orig) = (*handle, *start_box, orig.clone());
                let sides_x = matches!(
                    handle,
                    Handle::W | Handle::E | Handle::NW | Handle::NE | Handle::SW | Handle::SE
                );
                let sides_y = matches!(
                    handle,
                    Handle::N | Handle::S | Handle::NW | Handle::NE | Handle::SW | Handle::SE
                );
                let selected = self.selection.clone();
                let snapped = self.snap_point(p, sides_x, sides_y, &selected, !mods.ctrl);
                let rotated = orig.len() == 1 && orig[0].1.is_boxy() && orig[0].1.rotates();
                if rotated {
                    let original = &orig[0].1;
                    let angle = original.angle;
                    let c0 = start_box.center();
                    let p_local = rotate_point(snapped, c0, -angle);
                    let target = resize_box(handle, start_box, p_local, mods.shift);
                    let mut mapped = map_into(original, start_box, target);
                    let west = matches!(handle, Handle::W | Handle::NW | Handle::SW);
                    let east = matches!(handle, Handle::E | Handle::NE | Handle::SE);
                    let north = matches!(handle, Handle::N | Handle::NW | Handle::NE);
                    let south = matches!(handle, Handle::S | Handle::SW | Handle::SE);
                    let q = Pt::new(
                        if west {
                            start_box.right()
                        } else if east {
                            start_box.x
                        } else {
                            c0.x
                        },
                        if north {
                            start_box.bottom()
                        } else if south {
                            start_box.y
                        } else {
                            c0.y
                        },
                    );
                    let world_fixed = rotate_point(q, c0, angle);
                    let new_c = target.center();
                    let rotated_q = rotate_point(q, new_c, angle);
                    let new_centre = Pt::new(
                        world_fixed.x + new_c.x - rotated_q.x,
                        world_fixed.y + new_c.y - rotated_q.y,
                    );
                    mapped.x += new_centre.x - new_c.x;
                    mapped.y += new_centre.y - new_c.y;
                    self.doc.scene.elements[orig[0].0] = Arc::new(mapped);
                } else {
                    let target = resize_box(handle, start_box, snapped, mods.shift);
                    for (index, original) in orig {
                        self.doc.scene.elements[index] =
                            Arc::new(map_into(&original, start_box, target));
                    }
                }
                reflow(&mut self.doc.scene);
                true
            }
            Drag::Endpoint { index, element } => {
                let (index, element) = (*index, *element);
                let selected = self.selection.clone();
                let p = if mods.shift {
                    p
                } else {
                    self.snap_point(p, true, true, &selected, !mods.ctrl)
                };
                let e = Arc::make_mut(&mut self.doc.scene.elements[element]);
                let other = e.pts.get(if index == 0 { 1 } else { 0 }).copied();
                if let Some(slot) = e.pts.get_mut(index) {
                    *slot = match (mods.shift, other) {
                        (true, Some(other)) => snap_angle(other, p),
                        _ => p,
                    };
                }
                reflow(&mut self.doc.scene);
                true
            }
            Drag::Marquee { start, base } => {
                let rect = Rect::from_corners(*start, p);
                let mut chosen = base.clone();
                let scene = &self.doc.scene;
                chosen.extend(
                    scene
                        .query(&rect)
                        .into_iter()
                        .map(|i| &scene.elements[i])
                        .filter(|e| rect.contains_rect(&e.bounds()))
                        .map(|e| e.id),
                );
                self.marquee = Some(rect);
                self.selection = chosen;
                self.expand_groups();
                true
            }
        }
    }

    pub fn pointer_up(&mut self, screen: Pt, _mods: Mods) -> Option<Request> {
        if matches!(self.drag, Drag::Polyline { .. }) {
            return None;
        }
        let zoom = self.view.zoom;
        self.guides.clear();
        match std::mem::replace(&mut self.drag, Drag::Idle) {
            Drag::Idle | Drag::Pan { .. } | Drag::Polyline { .. } => {}
            Drag::Bend { .. } => self.doc.commit(),
            Drag::Rotate { .. } => self.doc.commit(),
            Drag::Erase { .. } => {
                let ids = std::mem::take(&mut self.erasing);
                if !ids.is_empty() {
                    erase_in_scene(&mut self.doc.scene, &ids);
                    self.doc.commit();
                    self.drop_missing();
                }
            }
            Drag::Create { id, start } => {
                let e = self.doc.scene.get(id)?;
                let (kind, from, end) = (e.kind, e.from, e.pts.last().copied());
                let tiny = match e.kind {
                    Kind::Line | Kind::Arrow => e
                        .pts
                        .first()
                        .zip(e.pts.last())
                        .is_none_or(|(a, b)| a.dist(*b) * zoom < MIN_BOX_PX),
                    _ => e.w * zoom < MIN_BOX_PX && e.h * zoom < MIN_BOX_PX,
                };
                if tiny && matches!(e.kind, Kind::Line | Kind::Arrow) {
                    self.update(id, |e| e.pts = vec![start]);
                    self.drag = Drag::Polyline { id, preview: false };
                    return None;
                } else {
                    if tiny {
                        // A click, not a drag: drop a ready-sized shape under the pointer.
                        self.update(id, |e| {
                            e.w = CLICK_BOX.0;
                            e.h = CLICK_BOX.1;
                            e.x = start.x - e.w / 2.0;
                            e.y = start.y - e.h / 2.0;
                        });
                    }
                    if let (Kind::Arrow, Some(end)) = (kind, end) {
                        // Dropped on a shape, the arrow's end follows it from now on.
                        let to = self.bind_target(end).filter(|target| Some(*target) != from);
                        self.update(id, |e| e.to = to);
                        reflow(&mut self.doc.scene);
                    }
                    self.doc.commit();
                    self.selection = BTreeSet::from([id]);
                    self.tool = Tool::Select;
                }
            }
            Drag::Pen { id } => {
                let epsilon = 0.5 / zoom;
                self.update(id, |e| e.pts = simplify(&e.pts, epsilon));
                self.doc.commit();
            }
            Drag::Move {
                moved,
                clicked,
                toggle_off,
                collapse,
                ..
            } => {
                if moved {
                    self.doc.commit();
                } else if toggle_off {
                    let group = self.doc.scene.get(clicked).and_then(|e| e.group);
                    self.selection.remove(&clicked);
                    if let Some(group) = group {
                        let mates: Vec<Id> = self
                            .doc
                            .scene
                            .elements
                            .iter()
                            .filter(|e| e.group == Some(group))
                            .map(|e| e.id)
                            .collect();
                        for id in mates {
                            self.selection.remove(&id);
                        }
                    }
                } else if collapse {
                    self.selection = BTreeSet::from([clicked]);
                }
            }
            Drag::Endpoint { index, element } => {
                let arrow = &self.doc.scene.elements[element];
                if arrow.kind == Kind::Arrow {
                    let id = arrow.id;
                    let end = arrow.pts.get(index).copied();
                    let other = if index == 0 { arrow.to } else { arrow.from };
                    if let Some(end) = end {
                        let target = self.bind_target(end).filter(|t| Some(*t) != other);
                        self.update(id, |e| {
                            if index == 0 {
                                e.from = target;
                            } else {
                                e.to = target;
                            }
                        });
                        reflow(&mut self.doc.scene);
                    }
                }
                self.doc.commit();
            }
            Drag::Resize { .. } => self.doc.commit(),
            Drag::Marquee { .. } => self.marquee = None,
        }
        let _ = screen;
        None
    }

    /// Abandon whatever is being dragged, putting the page back.
    pub fn cancel_gesture(&mut self) {
        if !matches!(
            self.drag,
            Drag::Idle | Drag::Pan { .. } | Drag::Marquee { .. }
        ) {
            self.doc.cancel();
        }
        self.drag = Drag::Idle;
        self.marquee = None;
        self.guides.clear();
        self.erasing.clear();
        self.drop_missing();
    }

    fn finish_polyline(&mut self) {
        let Drag::Polyline { id, preview } = std::mem::replace(&mut self.drag, Drag::Idle) else {
            return;
        };
        let Some(e) = self.doc.scene.get(id) else {
            return;
        };
        let kind = e.kind;
        let from = e.from;
        let mut pts = e.pts.clone();
        if preview && pts.len() > 1 {
            pts.pop();
        }
        let valid = pts.len() >= 2 && pts.windows(2).any(|w| w[0].dist(w[1]) >= 0.5);
        if !valid {
            self.doc.cancel();
            self.drop_missing();
            self.tool = Tool::Select;
            return;
        }
        let last = *pts.last().unwrap_or(&pts[0]);
        self.update(id, |e| e.pts = pts);
        if kind == Kind::Arrow {
            let to = self.bind_target(last).filter(|t| Some(*t) != from);
            self.update(id, |e| e.to = to);
        }
        reflow(&mut self.doc.scene);
        self.doc.commit();
        self.selection = BTreeSet::from([id]);
        self.tool = Tool::Select;
    }

    // ---- text ---------------------------------------------------------------

    fn begin_text(&mut self, at: Pt) -> Request {
        self.doc.begin();
        let id = self.add(Kind::Text, |e| {
            e.x = at.x;
            e.y = at.y;
        });
        self.selection = BTreeSet::from([id]);
        Request::EditText(id)
    }

    pub fn text_of(&self, id: Id) -> Option<&str> {
        self.doc.scene.get(id).map(|e| e.text.as_str())
    }

    /// Where a text element's box starts, for placing the input over it.
    pub fn bounds_of(&self, id: Id) -> Option<Rect> {
        self.doc.scene.get(id).map(Element::bounds)
    }

    /// The text box was confirmed. Blank text removes the element.
    pub fn finish_text(&mut self, id: Id, text: &str) {
        let is_text = self.doc.scene.get(id).is_some_and(|e| e.kind == Kind::Text);
        if text.trim().is_empty() && is_text {
            self.doc.scene.remove(&BTreeSet::from([id]));
            self.selection.remove(&id);
            reflow(&mut self.doc.scene);
        } else if text.trim().is_empty() {
            // A shape stays when its label is cleared.
            self.update(id, |e| e.text.clear());
        } else {
            self.update(id, |e| e.text = text.trim_end().to_owned());
        }
        self.doc.commit();
        self.tool = Tool::Select;
    }

    /// The text box was dismissed: a new box vanishes, an old one keeps its text.
    pub fn cancel_text(&mut self) {
        self.doc.cancel();
        self.drop_missing();
        self.tool = Tool::Select;
    }

    // ---- commands -----------------------------------------------------------

    pub fn select_all(&mut self) {
        self.selection = self.doc.scene.elements.iter().map(|e| e.id).collect();
    }

    pub fn delete_selected(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let ids = std::mem::take(&mut self.selection);
        self.doc.edit(|scene| erase_in_scene(scene, &ids));
        self.erasing.clear();
    }

    /// Delete `ids` as one undo step; arrows bound to them stay and unbind.
    pub fn erase(&mut self, ids: &BTreeSet<Id>) {
        if ids.is_empty() {
            return;
        }
        self.doc.edit(|scene| erase_in_scene(scene, ids));
        self.erasing.clear();
        self.drop_missing();
    }

    /// Mark everything the eraser swept between two scene points.
    fn erase_segment(&mut self, from: Pt, to: Pt) {
        let zoom = self.view.zoom;
        let tol = self.tol();
        let dist = Pt::new((to.x - from.x) * zoom, (to.y - from.y) * zoom).dist(Pt::default());
        let steps = ((dist / HIT_SLOP_PX).ceil() as usize).clamp(1, 512);
        let scene = &self.doc.scene;
        let mut hits = Vec::new();
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let p = Pt::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            if let Some(id) = scene.hit(p, tol) {
                hits.push(id);
            }
        }
        self.erasing.extend(hits);
    }

    /// The selection as clipboard text, or `None` when empty.
    pub fn copy_selection(&self) -> Option<String> {
        clipboard::encode(&self.doc.scene, &self.selection)
    }

    /// Copy the selection and delete it as one undo step.
    pub fn cut_selection(&mut self) -> Option<String> {
        let text = self.copy_selection()?;
        self.delete_selected();
        Some(text)
    }

    /// Paste clipboard text at `at` (or offset when `None`) or in place; plain text
    /// becomes a text element. Returns whether anything was pasted.
    pub fn paste_text(&mut self, text: &str, at: Option<Pt>, in_place: bool) -> bool {
        if let Some(elements) = clipboard::decode(text) {
            return self.paste_elements(elements, at, in_place);
        }
        if text.starts_with(clipboard::PREFIX) {
            return false;
        }
        let content = text.trim_end_matches(['\r', '\n']);
        if content.trim().is_empty() {
            return false;
        }
        let p = at.unwrap_or_else(|| {
            self.view
                .to_scene(Pt::new(DUPLICATE_OFFSET, DUPLICATE_OFFSET))
        });
        let style = self.style;
        let mut new_id = None;
        self.doc.edit(|scene| {
            new_id = Some(scene.add(Element {
                kind: Kind::Text,
                x: p.x,
                y: p.y,
                text: content.to_owned(),
                color: style.color,
                size: style.size,
                ..Element::default()
            }));
        });
        if let Some(id) = new_id {
            self.selection = BTreeSet::from([id]);
            self.tool = Tool::Select;
        }
        true
    }

    fn paste_elements(&mut self, elements: Vec<Element>, at: Option<Pt>, in_place: bool) -> bool {
        let bounds = elements
            .iter()
            .map(Element::bounds)
            .reduce(|a, b| a.union(&b))
            .unwrap_or_default();
        let (dx, dy) = if in_place {
            (0.0, 0.0)
        } else if let Some(p) = at {
            let c = bounds.center();
            (p.x - c.x, p.y - c.y)
        } else {
            (DUPLICATE_OFFSET, DUPLICATE_OFFSET)
        };
        let mut ids = BTreeSet::new();
        self.doc.edit(|scene| {
            let start = scene.elements.len();
            let mut renamed = BTreeMap::new();
            for mut e in elements {
                let old = e.id;
                if dx != 0.0 || dy != 0.0 {
                    e = e.translated(dx, dy);
                }
                let new = scene.add(e);
                renamed.insert(old, new);
                ids.insert(new);
            }
            let mut groups: BTreeMap<Id, Id> = BTreeMap::new();
            for e in &mut scene.elements[start..] {
                if let Some(old_group) = e.group {
                    let group = *groups.entry(old_group).or_insert(e.id);
                    Arc::make_mut(e).group = Some(group);
                }
                if e.kind == Kind::Arrow {
                    let arrow = Arc::make_mut(e);
                    arrow.from = arrow.from.and_then(|id| renamed.get(&id).copied());
                    arrow.to = arrow.to.and_then(|id| renamed.get(&id).copied());
                }
            }
        });
        self.selection = ids;
        self.tool = Tool::Select;
        true
    }

    pub fn duplicate_selected(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let selected = self.selection.clone();
        let mut ids = BTreeSet::new();
        self.doc.edit(|scene| {
            ids = duplicate_in_scene(scene, &selected, DUPLICATE_OFFSET);
        });
        self.selection = ids;
    }

    /// One-step layer move through unselected neighbours.
    pub fn restack_step(&mut self, forward: bool) {
        if self.selection.is_empty() {
            return;
        }
        let selected = self.selection.clone();
        self.doc.edit(|scene| {
            let n = scene.elements.len();
            if forward {
                for i in (0..n.saturating_sub(1)).rev() {
                    if selected.contains(&scene.elements[i].id)
                        && !selected.contains(&scene.elements[i + 1].id)
                    {
                        scene.elements.swap(i, i + 1);
                    }
                }
            } else {
                for i in 1..n {
                    if selected.contains(&scene.elements[i].id)
                        && !selected.contains(&scene.elements[i - 1].id)
                    {
                        scene.elements.swap(i - 1, i);
                    }
                }
            }
        });
    }

    /// Mirror the selection about its bounding box centre.
    pub fn flip(&mut self, horizontal: bool) {
        if self.selection.is_empty() {
            return;
        }
        let Some(b) = self.selection_bounds() else {
            return;
        };
        let (cx, cy) = (b.center().x, b.center().y);
        let selected = self.selection.clone();
        self.doc.edit(|scene| {
            for e in &mut scene.elements {
                if !selected.contains(&e.id) {
                    continue;
                }
                let element = Arc::make_mut(e);
                if horizontal {
                    if element.is_boxy() {
                        element.x = 2.0 * cx - element.x - element.w;
                    }
                    for p in &mut element.pts {
                        p.x = 2.0 * cx - p.x;
                    }
                    if let Some(bend) = &mut element.bend {
                        bend.x = 2.0 * cx - bend.x;
                    }
                    if element.text_align == Some(TextAlign::Left) {
                        element.text_align = Some(TextAlign::Right);
                    } else if element.text_align == Some(TextAlign::Right) {
                        element.text_align = Some(TextAlign::Left);
                    }
                } else {
                    if element.is_boxy() {
                        element.y = 2.0 * cy - element.y - element.h;
                    }
                    for p in &mut element.pts {
                        p.y = 2.0 * cy - p.y;
                    }
                    if let Some(bend) = &mut element.bend {
                        bend.y = 2.0 * cy - bend.y;
                    }
                }
            }
            reflow(scene);
        });
    }

    /// Rotate the selection about its own centre (used by the rotation drag and tests).
    pub fn rotate_selection(&mut self, delta: f32) {
        let Some(centre) = self.selection_bounds().map(|b| b.center()) else {
            return;
        };
        let selected = self.selection.clone();
        self.doc.edit(|scene| {
            for e in &mut scene.elements {
                if selected.contains(&e.id) {
                    let rotated = rotate_element_about(e, centre, delta);
                    *e = Arc::new(rotated);
                }
            }
            reflow(scene);
        });
    }

    pub fn set_arrow_type(&mut self, arrow_type: ArrowType) {
        self.style.arrow_type = arrow_type;
        self.restyle(|e| {
            if e.kind == Kind::Arrow {
                e.arrow_type = arrow_type;
                if arrow_type != ArrowType::Curved {
                    e.bend = None;
                }
            }
        });
    }

    pub fn toggle_grid(&mut self) {
        self.doc.edit(|scene| scene.grid = !scene.grid);
    }

    pub fn set_grid(&mut self, on: bool) {
        if self.doc.scene.grid != on {
            self.toggle_grid();
        }
    }

    /// Canvas background: 0 theme, 1 white, 2 paper, 3 dark.
    pub fn set_page(&mut self, page: u8) {
        let page = page.min(3);
        if self.doc.scene.page != page {
            self.doc.edit(|scene| scene.page = page);
        }
    }

    pub fn zoom_to_selection(&mut self, size: Pt) {
        let Some(b) = self.selection_bounds() else {
            return;
        };
        let pad = 60.0;
        let zx = (size.x - 2.0 * pad) / b.w.max(1.0);
        let zy = (size.y - 2.0 * pad) / b.h.max(1.0);
        let zoom = zx.min(zy).clamp(MIN_ZOOM, MAX_ZOOM);
        let c = b.center();
        self.view = View {
            zoom,
            origin: Pt::new(c.x - size.x / (2.0 * zoom), c.y - size.y / (2.0 * zoom)),
        };
    }

    pub fn nudge(&mut self, dx: f32, dy: f32) {
        if self.selection.is_empty() {
            return;
        }
        let selected = self.selection.clone();
        self.doc.edit(|scene| {
            for e in &mut scene.elements {
                if selected.contains(&e.id) {
                    *e = Arc::new(e.translated(dx, dy));
                }
            }
            detach(scene, &selected);
            reflow(scene);
        });
    }

    /// Reorder the selection to the front, or to the back, keeping its own order.
    pub fn restack(&mut self, front: bool) {
        let selected = self.selection.clone();
        self.doc.edit(|scene| {
            let (mut chosen, mut rest): (Vec<_>, Vec<_>) = std::mem::take(&mut scene.elements)
                .into_iter()
                .partition(|e| selected.contains(&e.id));
            scene.elements = Elements::from(if front {
                rest.append(&mut chosen);
                rest
            } else {
                chosen.append(&mut rest);
                chosen
            });
        });
    }

    pub fn set_color(&mut self, color: u8) {
        self.style.color = color;
        self.restyle(|e| {
            e.color = color;
            e.stroke = None;
        });
    }

    /// Stroke colour is the legacy `color` field, canonicalised on edit.
    pub fn set_stroke(&mut self, color: u8) {
        self.set_color(color);
    }

    pub fn set_bg(&mut self, bg: u8) {
        self.style.bg = Some(bg);
        self.restyle(|e| {
            if e.is_boxy() {
                e.bg = Some(bg);
            }
        });
    }

    pub fn set_dash(&mut self, dash: Dash) {
        self.style.dash = dash;
        self.restyle(|e| {
            if e.kind != Kind::Text {
                e.dash = dash;
            }
        });
    }

    pub fn set_opacity(&mut self, opacity: u8) {
        let opacity = opacity.min(100) / 10 * 10;
        self.style.opacity = opacity;
        let value = (opacity < 100).then_some(opacity);
        self.restyle(|e| e.opacity = value);
    }

    pub fn set_fill_style(&mut self, fill_style: Option<FillStyle>) {
        self.style.fill_style = fill_style;
        self.restyle(|e| {
            if e.is_boxy() {
                e.fill_style = fill_style;
                if fill_style.is_some() {
                    e.fill = true;
                }
            }
        });
    }

    pub fn set_head(&mut self, start: bool, head: ArrowHead) {
        if start {
            self.style.head_start = Some(head);
        } else {
            self.style.head_end = Some(head);
        }
        self.restyle(|e| {
            if e.kind == Kind::Arrow {
                if start {
                    e.head_start = Some(head);
                } else {
                    e.head_end = Some(head);
                }
            }
        });
    }

    pub fn set_font_family(&mut self, family: FontFamily) {
        let value = (family != FontFamily::Sans).then_some(family);
        self.style.font_family = value;
        self.restyle(|e| {
            if e.kind == Kind::Text || e.is_boxy() {
                e.font_family = value;
            }
        });
    }

    pub fn set_text_align(&mut self, align: TextAlign) {
        self.style.text_align = Some(align);
        self.restyle(|e| {
            if e.kind == Kind::Text || e.is_boxy() {
                e.text_align = Some(align);
            }
        });
    }

    pub fn set_text_size(&mut self, size: u8) {
        let size = size.min(3);
        self.style.text_size = Some(size);
        self.restyle(|e| {
            if e.kind == Kind::Text || e.is_boxy() {
                e.text_size = Some(size);
            }
        });
    }

    pub fn set_size(&mut self, size: u8) {
        self.style.size = size;
        self.restyle(|e| e.size = size);
    }

    pub fn toggle_fill(&mut self) {
        self.set_fill(!self.style.fill);
    }

    pub fn set_fill(&mut self, fill: bool) {
        self.style.fill = fill;
        if !fill {
            self.style.fill_style = None;
        }
        self.restyle(|e| {
            if e.is_boxy() {
                e.fill = fill;
                if !fill {
                    e.fill_style = None;
                }
            }
        });
    }

    pub fn toggle_round(&mut self) {
        self.set_round(!self.style.round);
    }

    pub fn set_round(&mut self, round: bool) {
        self.style.round = round;
        self.restyle(|e| {
            if e.kind == Kind::Rect {
                e.round = round;
            }
        });
    }

    fn restyle(&mut self, change: impl Fn(&mut Element)) {
        if self.selection.is_empty() {
            return;
        }
        let selected = self.selection.clone();
        self.doc.edit(|scene| {
            for e in &mut scene.elements {
                if selected.contains(&e.id) {
                    change(Arc::make_mut(e));
                }
            }
        });
    }

    pub fn undo(&mut self) {
        self.cancel_gesture();
        self.doc.undo();
        self.drop_missing();
    }

    pub fn redo(&mut self) {
        self.cancel_gesture();
        self.doc.redo();
        self.drop_missing();
    }

    /// Keep the selection to elements that still exist.
    fn drop_missing(&mut self) {
        let alive: BTreeSet<Id> = self.doc.scene.elements.iter().map(|e| e.id).collect();
        self.selection.retain(|id| alive.contains(id));
    }

    /// A key by name (`"v"`, `"delete"`, `"left"`…), as the window reports it.
    pub fn key(&mut self, key: &str, mods: Mods) -> Keyed {
        if matches!(self.drag, Drag::Polyline { .. }) && matches!(key, "enter" | "escape") {
            self.finish_polyline();
            return Keyed::Handled;
        }
        if mods.ctrl {
            match key {
                "a" => self.select_all(),
                "d" => self.duplicate_selected(),
                "z" if mods.shift => self.redo(),
                "z" => self.undo(),
                "y" => self.redo(),
                "g" if mods.shift => self.group_selected(),
                "u" if mods.shift => self.ungroup_selected(),
                "]" if mods.shift => self.restack(true),
                "]" => self.restack_step(true),
                "[" if mods.shift => self.restack(false),
                "[" => self.restack_step(false),
                "'" => self.toggle_grid(),
                _ => return Keyed::Ignored,
            }
            return Keyed::Handled;
        }
        let step = if mods.shift { 10.0 } else { 1.0 };
        match key {
            "0" if mods.shift => return Keyed::Request(Request::ZoomReset),
            "=" | "+" => return Keyed::Request(Request::ZoomIn),
            "-" | "_" => return Keyed::Request(Request::ZoomOut),
            "h" if mods.shift => self.flip(true),
            "v" if mods.shift => self.flip(false),
            "2" if mods.shift => return Keyed::Request(Request::ZoomSelection),
            "h" => self.set_tool(Tool::Hand),
            "e" | "0" if !mods.shift => self.set_tool(Tool::Eraser),
            "v" | "1" if !mods.shift => self.set_tool(Tool::Select),
            "r" | "2" => self.set_tool(Tool::Rect),
            "d" | "3" => self.set_tool(Tool::Diamond),
            "o" | "4" => self.set_tool(Tool::Ellipse),
            "a" | "5" => self.set_tool(Tool::Arrow),
            "l" | "6" => self.set_tool(Tool::Line),
            "p" | "7" => self.set_tool(Tool::Pen),
            "t" | "8" => self.set_tool(Tool::Text),
            "1" => return Keyed::Request(Request::Fit),
            "enter" => {
                let mut chosen = self
                    .doc
                    .scene
                    .elements
                    .iter()
                    .filter(|e| self.selection.contains(&e.id));
                if let (Some(only), None) = (chosen.next(), chosen.next())
                    && (only.is_boxy() || only.kind == Kind::Text || only.kind == Kind::Arrow)
                {
                    let id = only.id;
                    self.doc.begin();
                    return Keyed::Request(Request::EditText(id));
                }
                return Keyed::Ignored;
            }
            "escape" => {
                if self.busy() {
                    self.cancel_gesture();
                } else if self.tool != Tool::Select {
                    self.tool = Tool::Select;
                } else {
                    self.selection.clear();
                }
            }
            "delete" | "backspace" => self.delete_selected(),
            "left" => self.nudge(-step, 0.0),
            "right" => self.nudge(step, 0.0),
            "up" => self.nudge(0.0, -step),
            "down" => self.nudge(0.0, step),
            _ => return Keyed::Ignored,
        }
        Keyed::Handled
    }

    // ---- helpers ------------------------------------------------------------

    fn add(&mut self, kind: Kind, init: impl FnOnce(&mut Element)) -> Id {
        let boxy = matches!(kind, Kind::Rect | Kind::Ellipse | Kind::Diamond);
        let fill = self.style.fill && boxy;
        let text_like = kind == Kind::Text || boxy;
        let mut e = Element {
            kind,
            color: self.style.color,
            size: self.style.size,
            fill,
            round: self.style.round && kind == Kind::Rect,
            bg: if boxy { self.style.bg } else { None },
            dash: if kind == Kind::Text {
                Dash::Solid
            } else {
                self.style.dash
            },
            opacity: (self.style.opacity < 100).then_some(self.style.opacity),
            fill_style: if fill { self.style.fill_style } else { None },
            head_start: if kind == Kind::Arrow {
                self.style.head_start
            } else {
                None
            },
            head_end: if kind == Kind::Arrow {
                self.style.head_end
            } else {
                None
            },
            arrow_type: if kind == Kind::Arrow {
                self.style.arrow_type
            } else {
                ArrowType::Straight
            },
            font_family: if text_like {
                self.style.font_family
            } else {
                None
            },
            text_align: if text_like {
                self.style.text_align
            } else {
                None
            },
            text_size: if text_like {
                self.style.text_size
            } else {
                None
            },
            ..Element::default()
        };
        init(&mut e);
        self.doc.scene.add(e)
    }

    /// The box an arrow end dropped at `p` attaches to: the smallest one under it.
    fn bind_target(&self, p: Pt) -> Option<Id> {
        let tol = self.tol();
        self.doc
            .scene
            .elements
            .iter()
            .filter(|e| e.is_boxy() && e.bounds().inflate(tol).contains(p))
            .min_by(|a, b| {
                let area = |e: &Element| e.w * e.h;
                area(a).total_cmp(&area(b))
            })
            .map(|e| e.id)
    }

    fn update(&mut self, id: Id, change: impl FnOnce(&mut Element)) {
        if let Some(index) = self.doc.scene.index_of(id) {
            change(Arc::make_mut(&mut self.doc.scene.elements[index]));
        }
    }
}

/// Copy the selected elements into `scene`; returns the new ids. `offset` moves the
/// copies (0,0 for an Alt-drag).
fn duplicate_in_scene(scene: &mut Scene, selected: &BTreeSet<Id>, offset: f32) -> BTreeSet<Id> {
    let copies: Vec<Element> = scene
        .elements
        .iter()
        .filter(|e| selected.contains(&e.id))
        .map(|e| e.translated(offset, offset))
        .collect();
    let originals: Vec<Id> = scene
        .elements
        .iter()
        .filter(|e| selected.contains(&e.id))
        .map(|e| e.id)
        .collect();
    let mut ids = BTreeSet::new();
    let mut renamed = BTreeMap::new();
    for (copy, old) in copies.into_iter().zip(originals) {
        let new = scene.add(copy);
        renamed.insert(old, new);
        ids.insert(new);
    }
    // A copied arrow follows the copy of its shape; with no copy it stays free.
    for e in &mut scene.elements {
        if ids.contains(&e.id) && e.kind == Kind::Arrow {
            let arrow = Arc::make_mut(e);
            arrow.from = arrow.from.and_then(|id| renamed.get(&id).copied());
            arrow.to = arrow.to.and_then(|id| renamed.get(&id).copied());
        }
    }
    // Copies of a group form a group of their own, not part of the original.
    let mut groups: BTreeMap<Id, Id> = BTreeMap::new();
    for e in &mut scene.elements {
        if let (true, Some(group)) = (ids.contains(&e.id), e.group) {
            let copy = *groups.entry(group).or_insert(e.id);
            Arc::make_mut(e).group = Some(copy);
        }
    }
    reflow(scene);
    ids
}

fn selection_bounds_in(scene: &Scene, selection: &BTreeSet<Id>) -> Option<Rect> {
    scene
        .elements
        .iter()
        .filter(|e| selection.contains(&e.id))
        .map(|e| e.bounds())
        .reduce(|a, b| a.union(&b))
}

fn selected_with_index_in(scene: &Scene, selection: &BTreeSet<Id>) -> Vec<(usize, Arc<Element>)> {
    scene
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| selection.contains(&e.id))
        .map(|(i, e)| (i, Arc::clone(e)))
        .collect()
}

/// Remove elements and unbind arrows that pointed at them.
fn erase_in_scene(scene: &mut Scene, ids: &BTreeSet<Id>) {
    scene.remove(ids);
    reflow(scene);
}

/// An arrow that moves without the shape it is bound to comes off that shape.
fn detach(scene: &mut Scene, moving: &BTreeSet<Id>) {
    for e in &mut scene.elements {
        if e.kind != Kind::Arrow || !moving.contains(&e.id) {
            continue;
        }
        let stays = |end: Option<Id>| end.is_none_or(|id| moving.contains(&id));
        if !stays(e.from) || !stays(e.to) {
            let arrow = Arc::make_mut(e);
            if !stays(arrow.from) {
                arrow.from = None;
            }
            if !stays(arrow.to) {
                arrow.to = None;
            }
        }
    }
}

/// Keep every bound arrow glued to its shapes: each end sits where the line to the other
/// end leaves the shape's outline. A binding to a shape that is gone is dropped, which
/// leaves that end where it was.
pub(crate) fn reflow(scene: &mut Scene) {
    let bound = |e: &Element| e.kind == Kind::Arrow && (e.from.is_some() || e.to.is_some());
    if !scene.elements.iter().any(|e| bound(e)) {
        return;
    }
    let boxes: HashMap<Id, usize> = scene
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.is_boxy())
        .map(|(i, e)| (e.id, i))
        .collect();
    for i in 0..scene.elements.len() {
        let change = {
            let arrow = &scene.elements[i];
            if !bound(arrow) {
                continue;
            }
            let (Some(&a), Some(&b)) = (arrow.pts.first(), arrow.pts.last()) else {
                continue;
            };
            let shape = |id: Option<Id>| {
                id.and_then(|id| boxes.get(&id))
                    .map(|&k| &scene.elements[k])
            };
            let (from, to) = (shape(arrow.from), shape(arrow.to));
            let centre = |s: Option<&Arc<Element>>| s.map(|s| s.bounds().center());
            let new_a = from.map_or(a, |s| s.boundary_toward(centre(to).unwrap_or(b)));
            let new_b = to.map_or(b, |s| s.boundary_toward(centre(from).unwrap_or(a)));
            let lost_from = arrow.from.is_some() && from.is_none();
            let lost_to = arrow.to.is_some() && to.is_none();
            (new_a != a || new_b != b || lost_from || lost_to)
                .then_some((new_a, new_b, a, b, lost_from, lost_to))
        };
        if let Some((a, b, old_a, old_b, lost_from, lost_to)) = change {
            let arrow = Arc::make_mut(&mut scene.elements[i]);
            if lost_from {
                arrow.from = None;
            }
            if lost_to {
                arrow.to = None;
            }
            if arrow.arrow_type == ArrowType::Curved
                && let Some(bend) = &mut arrow.bend
            {
                bend.x += (a.x + b.x - old_a.x - old_b.x) / 2.0;
                bend.y += (a.y + b.y - old_a.y - old_b.y) / 2.0;
            }
            if let Some(first) = arrow.pts.first_mut() {
                *first = a;
            }
            if let Some(last) = arrow.pts.last_mut() {
                *last = b;
            }
        }
    }
}

/// `end` on the nearest 45-degree line through `start`.
fn snap_angle(start: Pt, end: Pt) -> Pt {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (dy.atan2(dx) / step).round() * step;
    let length = dx.hypot(dy);
    Pt::new(
        start.x + length * angle.cos(),
        start.y + length * angle.sin(),
    )
}

/// The corner that makes a square from `start` towards `end`.
fn square_corner(start: Pt, end: Pt) -> Pt {
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let side = dx.abs().max(dy.abs());
    Pt::new(
        start.x + side * if dx < 0.0 { -1.0 } else { 1.0 },
        start.y + side * if dy < 0.0 { -1.0 } else { 1.0 },
    )
}

/// The box a resize handle drags to. The opposite side stays put; a box cannot be
/// turned inside out, only shrunk to `MIN_SIZE`.
fn resize_box(handle: Handle, start: Rect, p: Pt, keep_ratio: bool) -> Rect {
    let (mut left, mut right, mut top, mut bottom) =
        (start.x, start.right(), start.y, start.bottom());
    let west = matches!(handle, Handle::W | Handle::NW | Handle::SW);
    let east = matches!(handle, Handle::E | Handle::NE | Handle::SE);
    let north = matches!(handle, Handle::N | Handle::NE | Handle::NW);
    let south = matches!(handle, Handle::S | Handle::SE | Handle::SW);
    if west {
        left = p.x.min(right - MIN_SIZE);
    }
    if east {
        right = p.x.max(left + MIN_SIZE);
    }
    if north {
        top = p.y.min(bottom - MIN_SIZE);
    }
    if south {
        bottom = p.y.max(top + MIN_SIZE);
    }
    if keep_ratio && start.w > 0.0 && start.h > 0.0 && (west || east) && (north || south) {
        let scale = ((right - left) / start.w).max((bottom - top) / start.h);
        let (w, h) = (start.w * scale, start.h * scale);
        if west {
            left = right - w;
        } else {
            right = left + w;
        }
        if north {
            top = bottom - h;
        } else {
            bottom = top + h;
        }
    }
    Rect::new(left, top, right - left, bottom - top)
}

fn rotate_element_about(e: &Element, centre: Pt, delta: f32) -> Element {
    let mut out = e.clone();
    if out.is_boxy() || out.kind == Kind::Text {
        let c0 = e.local_bounds().center();
        let c1 = rotate_point(c0, centre, delta);
        out.x += c1.x - c0.x;
        out.y += c1.y - c0.y;
        out.angle = round2(e.angle + delta);
    } else {
        for p in &mut out.pts {
            *p = rotate_point(*p, centre, delta);
        }
        if let Some(bend) = &mut out.bend {
            *bend = rotate_point(*bend, centre, delta);
        }
    }
    out
}

/// `e` carried from `old` (the selection box) into `new`.
fn map_into(e: &Element, old: Rect, new: Rect) -> Element {
    let (sx, sy) = (
        if old.w > 0.0 { new.w / old.w } else { 1.0 },
        if old.h > 0.0 { new.h / old.h } else { 1.0 },
    );
    let map_x = |x: f32| new.x + (x - old.x) * sx;
    let map_y = |y: f32| new.y + (y - old.y) * sy;
    let mut out = e.clone();
    out.x = map_x(e.x);
    out.y = map_y(e.y);
    if e.kind != Kind::Text {
        out.w = e.w * sx;
        out.h = e.h * sy;
    }
    for p in &mut out.pts {
        *p = Pt::new(map_x(p.x), map_y(p.y));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods {
        shift: false,
        ctrl: false,
        alt: false,
    };
    const SHIFT: Mods = Mods {
        shift: true,
        ctrl: false,
        alt: false,
    };
    const CTRL: Mods = Mods {
        shift: false,
        ctrl: true,
        alt: false,
    };

    fn at(x: f32, y: f32) -> Pt {
        Pt::new(x, y)
    }

    fn drag(ed: &mut Editor, from: Pt, to: Pt) {
        ed.pointer_down(from, NONE, 1);
        ed.pointer_move(to, NONE);
        ed.pointer_up(to, NONE);
    }

    fn with_rect() -> (Editor, Id) {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(10.0, 10.0), at(110.0, 70.0));
        let id = ed.scene().elements[0].id;
        (ed, id)
    }

    #[test]
    fn dragging_a_rect_makes_one_and_selects_it() {
        let (ed, id) = with_rect();
        let e = ed.scene().get(id).expect("exists");
        assert_eq!((e.x, e.y, e.w, e.h), (10.0, 10.0, 100.0, 60.0));
        assert_eq!(ed.selection, BTreeSet::from([id]));
        assert_eq!(ed.tool, Tool::Select);
        assert!(ed.doc.can_undo());
    }

    #[test]
    fn a_click_with_a_shape_tool_drops_a_ready_sized_shape() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Ellipse);
        ed.pointer_down(at(200.0, 100.0), NONE, 1);
        ed.pointer_up(at(200.0, 100.0), NONE);
        let e = &ed.scene().elements[0];
        assert_eq!((e.w, e.h), CLICK_BOX);
        assert_eq!(e.bounds().center(), at(200.0, 100.0));
    }

    #[test]
    fn a_click_with_a_line_tool_starts_a_polyline_and_escape_drops_it() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Arrow);
        ed.pointer_down(at(5.0, 5.0), NONE, 1);
        ed.pointer_up(at(5.0, 5.0), NONE);
        assert!(ed.busy(), "waiting for the next click");
        ed.key("escape", NONE);
        assert!(ed.scene().is_empty());
        assert!(!ed.doc.can_undo());
    }

    #[test]
    fn shift_makes_squares_and_straight_lines() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Rect);
        ed.pointer_down(at(0.0, 0.0), SHIFT, 1);
        ed.pointer_move(at(80.0, 30.0), SHIFT);
        ed.pointer_up(at(80.0, 30.0), SHIFT);
        let e = &ed.scene().elements[0];
        assert_eq!((e.w, e.h), (80.0, 80.0));

        ed.set_tool(Tool::Line);
        ed.pointer_down(at(0.0, 0.0), SHIFT, 1);
        ed.pointer_move(at(100.0, 8.0), SHIFT);
        ed.pointer_up(at(100.0, 8.0), SHIFT);
        let line = &ed.scene().elements[1];
        assert!(line.pts[1].y.abs() < 0.01, "snapped to horizontal");
    }

    #[test]
    fn moving_is_one_undo_step() {
        let (mut ed, id) = with_rect();
        // The top edge, away from the handles at the corners and midpoints.
        drag(&mut ed, at(30.0, 10.0), at(60.0, 50.0));
        let e = ed.scene().get(id).expect("exists");
        assert_eq!((e.x, e.y), (40.0, 50.0));
        ed.undo();
        let e = ed.scene().get(id).expect("exists");
        assert_eq!((e.x, e.y), (10.0, 10.0));
        ed.redo();
        assert_eq!(ed.scene().get(id).expect("exists").x, 40.0);
    }

    #[test]
    fn a_tiny_wobble_is_a_click_not_a_move() {
        let (mut ed, id) = with_rect();
        let steps = ed.doc.can_undo();
        drag(&mut ed, at(30.0, 10.0), at(31.0, 11.0));
        assert_eq!(ed.scene().get(id).expect("exists").x, 10.0);
        assert_eq!(ed.doc.can_undo(), steps);
    }

    #[test]
    fn click_selects_and_empty_click_clears() {
        let (mut ed, id) = with_rect();
        ed.selection.clear();
        ed.pointer_down(at(60.0, 10.0), NONE, 1);
        ed.pointer_up(at(60.0, 10.0), NONE);
        assert_eq!(ed.selection, BTreeSet::from([id]));
        ed.pointer_down(at(400.0, 400.0), NONE, 1);
        ed.pointer_up(at(400.0, 400.0), NONE);
        assert!(ed.selection.is_empty());
    }

    #[test]
    fn shift_click_adds_and_removes() {
        let (mut ed, a) = with_rect();
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(200.0, 200.0), at(260.0, 260.0));
        let b = ed.scene().elements[1].id;
        assert_eq!(ed.selection, BTreeSet::from([b]));
        ed.pointer_down(at(60.0, 10.0), SHIFT, 1);
        ed.pointer_up(at(60.0, 10.0), SHIFT);
        assert_eq!(ed.selection, BTreeSet::from([a, b]));
        ed.pointer_down(at(60.0, 10.0), SHIFT, 1);
        ed.pointer_up(at(60.0, 10.0), SHIFT);
        assert_eq!(ed.selection, BTreeSet::from([b]));
    }

    #[test]
    fn marquee_selects_what_it_contains() {
        let (mut ed, a) = with_rect();
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(300.0, 300.0), at(340.0, 340.0));
        ed.selection.clear();
        ed.pointer_down(at(-10.0, -10.0), NONE, 1);
        ed.pointer_move(at(150.0, 100.0), NONE);
        assert!(ed.marquee.is_some());
        ed.pointer_up(at(150.0, 100.0), NONE);
        assert_eq!(ed.selection, BTreeSet::from([a]));
        assert!(ed.marquee.is_none());
    }

    #[test]
    fn resizing_from_a_corner_keeps_the_opposite_one() {
        let (mut ed, id) = with_rect();
        drag(&mut ed, at(110.0, 70.0), at(210.0, 170.0));
        let e = ed.scene().get(id).expect("exists");
        assert_eq!((e.x, e.y, e.w, e.h), (10.0, 10.0, 200.0, 160.0));
        // It cannot be turned inside out.
        drag(&mut ed, at(210.0, 170.0), at(-50.0, -50.0));
        let e = ed.scene().get(id).expect("exists");
        assert_eq!((e.x, e.y), (10.0, 10.0));
        assert_eq!((e.w, e.h), (MIN_SIZE, MIN_SIZE));
    }

    #[test]
    fn resizing_several_scales_them_together() {
        let (mut ed, a) = with_rect();
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(110.0, 70.0), at(210.0, 130.0));
        ed.select_all();
        // Selection is (10,10)-(210,130); double its width.
        drag(&mut ed, at(210.0, 70.0), at(410.0, 70.0));
        let first = ed.scene().get(a).expect("exists");
        assert_eq!((first.x, first.w), (10.0, 200.0));
        let second = &ed.scene().elements[1];
        assert_eq!((second.x, second.w), (210.0, 200.0));
    }

    #[test]
    fn a_line_is_reshaped_by_its_ends() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Line);
        drag(&mut ed, at(0.0, 0.0), at(100.0, 0.0));
        assert_eq!(ed.handles().len(), 2);
        drag(&mut ed, at(100.0, 0.0), at(100.0, 50.0));
        let line = &ed.scene().elements[0];
        assert_eq!(line.pts, vec![at(0.0, 0.0), at(100.0, 50.0)]);
    }

    #[test]
    fn the_pen_thins_its_points() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Pen);
        ed.pointer_down(at(0.0, 0.0), NONE, 1);
        for i in 1..=200 {
            ed.pointer_move(at(i as f32, 0.0), NONE);
        }
        ed.pointer_up(at(200.0, 0.0), NONE);
        let stroke = &ed.scene().elements[0];
        assert_eq!(stroke.kind, Kind::Path);
        assert_eq!(stroke.pts.len(), 2);
        assert_eq!(ed.tool, Tool::Pen, "the pen stays picked");
    }

    #[test]
    fn text_flow() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Text);
        let Some(Request::EditText(id)) = ed.pointer_down(at(30.0, 40.0), NONE, 1) else {
            panic!("the text tool asks for an input");
        };
        assert!(ed.busy(), "saving waits for the input");
        ed.finish_text(id, "hello");
        assert_eq!(ed.text_of(id), Some("hello"));
        assert!(!ed.busy());
        assert_eq!(ed.tool, Tool::Select);

        // Double-click edits; a blank answer deletes.
        let Some(Request::EditText(again)) = ed.pointer_down(at(31.0, 41.0), NONE, 2) else {
            panic!("double-click edits text");
        };
        assert_eq!(again, id);
        ed.finish_text(id, "  ");
        assert!(ed.scene().is_empty());
        ed.undo();
        assert_eq!(ed.text_of(id), Some("hello"));
    }

    #[test]
    fn cancelling_a_new_text_leaves_nothing() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Text);
        ed.pointer_down(at(0.0, 0.0), NONE, 1);
        ed.cancel_text();
        assert!(ed.scene().is_empty());
        assert!(!ed.doc.can_undo());
        assert!(ed.selection.is_empty());
    }

    #[test]
    fn double_click_on_empty_page_starts_a_text() {
        let mut ed = Editor::default();
        assert!(matches!(
            ed.pointer_down(at(10.0, 10.0), NONE, 2),
            Some(Request::EditText(_))
        ));
    }

    #[test]
    fn delete_duplicate_and_nudge() {
        let (mut ed, id) = with_rect();
        ed.key("right", SHIFT);
        assert_eq!(ed.scene().get(id).expect("exists").x, 20.0);
        ed.key("d", CTRL);
        assert_eq!(ed.scene().elements.len(), 2);
        assert_eq!(ed.selection.len(), 1);
        assert!(!ed.selection.contains(&id), "the copy is selected");
        ed.key("delete", NONE);
        assert_eq!(ed.scene().elements.len(), 1);
        ed.key("z", CTRL);
        assert_eq!(ed.scene().elements.len(), 2);
    }

    #[test]
    fn style_changes_hit_the_selection_and_the_next_shape() {
        let (mut ed, id) = with_rect();
        ed.set_color(4);
        ed.toggle_fill();
        let e = ed.scene().get(id).expect("exists");
        assert_eq!((e.color, e.fill), (4, true));
        ed.set_tool(Tool::Ellipse);
        drag(&mut ed, at(300.0, 300.0), at(360.0, 340.0));
        let next = ed.scene().elements.last().expect("one");
        assert_eq!((next.color, next.fill), (4, true));
    }

    #[test]
    fn restack_moves_the_selection() {
        let (mut ed, a) = with_rect();
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(300.0, 300.0), at(340.0, 340.0));
        ed.selection = BTreeSet::from([a]);
        ed.key("]", CTRL);
        assert_eq!(ed.scene().elements.last().expect("one").id, a);
        ed.key("[", CTRL);
        assert_eq!(ed.scene().elements[0].id, a);
    }

    #[test]
    fn keys_pick_tools_and_escape_backs_out() {
        let mut ed = Editor::default();
        assert_eq!(ed.key("r", NONE), Keyed::Handled);
        assert_eq!(ed.tool, Tool::Rect);
        ed.key("escape", NONE);
        assert_eq!(ed.tool, Tool::Select);
        assert_eq!(ed.key("1", SHIFT), Keyed::Request(Request::Fit));
        assert_eq!(ed.key("q", NONE), Keyed::Ignored);
    }

    #[test]
    fn escape_cancels_a_drag() {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Rect);
        ed.pointer_down(at(0.0, 0.0), NONE, 1);
        ed.pointer_move(at(50.0, 50.0), NONE);
        assert!(ed.busy());
        ed.key("escape", NONE);
        assert!(ed.scene().is_empty());
        assert!(!ed.busy());
    }

    #[test]
    fn zoom_keeps_the_point_under_the_pointer() {
        let mut ed = Editor::default();
        let before = ed.view.to_scene(at(300.0, 200.0));
        ed.zoom_at(at(300.0, 200.0), 2.0);
        let after = ed.view.to_scene(at(300.0, 200.0));
        assert!(before.dist(after) < 1e-3);
        assert_eq!(ed.view.zoom, 2.0);
        for _ in 0..50 {
            ed.zoom_at(at(0.0, 0.0), 2.0);
        }
        assert_eq!(ed.view.zoom, MAX_ZOOM);
    }

    #[test]
    fn pan_moves_the_page_with_the_pointer() {
        let mut ed = Editor::default();
        ed.pan_start(at(100.0, 100.0));
        ed.pointer_move(at(130.0, 90.0), NONE);
        ed.pointer_up(at(130.0, 90.0), NONE);
        assert_eq!(ed.view.origin, at(-30.0, 10.0));
    }

    #[test]
    fn fit_shows_the_whole_page() {
        let (mut ed, _) = with_rect();
        ed.fit(at(800.0, 600.0));
        let corner = ed.view.to_screen(at(110.0, 70.0));
        assert!((0.0..=800.0).contains(&corner.x) && (0.0..=600.0).contains(&corner.y));
        let mut empty = Editor::default();
        empty.fit(at(800.0, 600.0));
        assert_eq!(empty.view, View::default());
    }

    #[test]
    fn handles_follow_the_zoom_for_hit_testing() {
        let (mut ed, id) = with_rect();
        ed.zoom_at(at(0.0, 0.0), 4.0);
        // The SE corner is at screen (440, 280); 8px away still grabs it.
        let corner = ed.view.to_screen(at(110.0, 70.0));
        assert_eq!(
            ed.hover(at(corner.x + 5.0, corner.y)),
            Cursor::Resize(Handle::SE)
        );
        assert_eq!(ed.hover(at(corner.x + 60.0, corner.y)), Cursor::Default);
        let _ = id;
    }

    fn two_boxes_and_an_arrow() -> (Editor, Id, Id, Id) {
        let mut ed = Editor::default();
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(0.0, 0.0), at(100.0, 60.0));
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(300.0, 0.0), at(400.0, 60.0));
        ed.set_tool(Tool::Arrow);
        drag(&mut ed, at(50.0, 30.0), at(350.0, 30.0));
        let ids: Vec<Id> = ed.scene().elements.iter().map(|e| e.id).collect();
        (ed, ids[0], ids[1], ids[2])
    }

    #[test]
    fn an_arrow_dropped_on_shapes_binds_and_sits_on_their_outlines() {
        let (ed, a, b, arrow) = two_boxes_and_an_arrow();
        let arrow = ed.scene().get(arrow).expect("arrow");
        assert_eq!((arrow.from, arrow.to), (Some(a), Some(b)));
        assert_eq!(arrow.pts, vec![at(100.0, 30.0), at(300.0, 30.0)]);
    }

    #[test]
    fn a_bound_arrow_follows_its_shapes_through_move_resize_and_undo() {
        let (mut ed, a, b, arrow) = two_boxes_and_an_arrow();
        ed.selection = BTreeSet::from([b]);
        ed.nudge(0.0, 90.0);
        let moved = ed.scene().get(arrow).expect("arrow").pts.clone();
        assert_eq!(moved[1].x, 300.0, "still on the left edge of the moved box");
        assert!(moved[1].y > 30.0 && moved[1].y <= 150.0);
        assert!(moved[0].y > 30.0, "the other end turns towards it too");

        // Dragging the first box wider pushes the arrow's start out with its edge.
        ed.selection = BTreeSet::from([a]);
        drag(&mut ed, at(100.0, 30.0), at(150.0, 30.0));
        let widened = ed.scene().get(arrow).expect("arrow").pts[0];
        assert!(
            (widened.x - 150.0).abs() < 1.0,
            "start follows the new edge: {widened:?}"
        );

        ed.undo();
        ed.undo();
        assert_eq!(
            ed.scene().get(arrow).expect("arrow").pts,
            vec![at(100.0, 30.0), at(300.0, 30.0)]
        );
    }

    #[test]
    fn deleting_a_shape_frees_the_arrow_where_it_was() {
        let (mut ed, a, _, arrow) = two_boxes_and_an_arrow();
        ed.selection = BTreeSet::from([a]);
        ed.delete_selected();
        let arrow = ed.scene().get(arrow).expect("arrow survives");
        assert_eq!(arrow.from, None);
        assert!(arrow.to.is_some());
        assert_eq!(arrow.pts[0], at(100.0, 30.0), "the free end stays put");
    }

    #[test]
    fn moving_an_arrow_by_itself_unbinds_it() {
        let (mut ed, _, _, arrow) = two_boxes_and_an_arrow();
        ed.selection = BTreeSet::from([arrow]);
        ed.nudge(0.0, 10.0);
        let arrow = ed.scene().get(arrow).expect("arrow");
        assert_eq!((arrow.from, arrow.to), (None, None));
        assert_eq!(arrow.pts[0].y, 40.0);
    }

    #[test]
    fn dragging_an_end_onto_another_shape_rebinds_it() {
        let (mut ed, a, b, arrow) = two_boxes_and_an_arrow();
        ed.set_tool(Tool::Ellipse);
        drag(&mut ed, at(150.0, 200.0), at(250.0, 260.0));
        let c = ed.scene().elements.last().expect("ellipse").id;
        ed.selection = BTreeSet::from([arrow]);
        drag(&mut ed, at(300.0, 30.0), at(200.0, 230.0));
        let rebound = ed.scene().get(arrow).expect("arrow").clone();
        assert_eq!((rebound.from, rebound.to), (Some(a), Some(c)));
        let _ = b;
        // And off every shape, it comes loose.
        drag(&mut ed, rebound.pts[1], at(600.0, 600.0));
        assert_eq!(ed.scene().elements[2].to, None);
    }

    #[test]
    fn duplicating_shapes_with_their_arrow_rewires_the_copy() {
        let (mut ed, _, _, _) = two_boxes_and_an_arrow();
        ed.select_all();
        ed.duplicate_selected();
        assert_eq!(ed.scene().elements.len(), 6);
        let copies: Vec<_> = ed.scene().elements[3..].to_vec();
        let arrow = copies
            .iter()
            .find(|e| e.kind == Kind::Arrow)
            .expect("copy of the arrow");
        let ids: Vec<Id> = copies
            .iter()
            .filter(|e| e.is_boxy())
            .map(|e| e.id)
            .collect();
        assert_eq!((arrow.from, arrow.to), (Some(ids[0]), Some(ids[1])));
        // Copying only the arrow leaves it free instead of tied to the originals.
        let (mut ed, _, _, arrow_id) = two_boxes_and_an_arrow();
        ed.selection = BTreeSet::from([arrow_id]);
        ed.duplicate_selected();
        let copy = ed.scene().elements.last().expect("copy");
        assert_eq!((copy.from, copy.to), (None, None));
    }

    #[test]
    fn labels_live_on_shapes_and_survive_clearing() {
        let (mut ed, a, _, _) = two_boxes_and_an_arrow();
        ed.selection = BTreeSet::from([a]);
        let Keyed::Request(Request::EditText(id)) = ed.key("enter", NONE) else {
            panic!("enter edits the selected shape's label");
        };
        assert_eq!(id, a);
        ed.finish_text(id, "Start");
        assert_eq!(ed.text_of(a), Some("Start"));
        // A labelled box is picked from inside, not only on its outline.
        ed.selection.clear();
        ed.pointer_down(at(50.0, 20.0), NONE, 1);
        ed.pointer_up(at(50.0, 20.0), NONE);
        assert_eq!(ed.selection, BTreeSet::from([a]));
        // Double-click edits it; clearing the text keeps the shape.
        let Some(Request::EditText(again)) = ed.pointer_down(at(50.0, 20.0), NONE, 2) else {
            panic!("double-click edits a shape's label");
        };
        ed.finish_text(again, "");
        assert_eq!(ed.text_of(a), Some(""));
        assert!(ed.scene().get(a).is_some());
    }

    #[test]
    fn round_corners_apply_to_selected_and_new_boxes() {
        let (mut ed, a, _, _) = two_boxes_and_an_arrow();
        ed.selection = BTreeSet::from([a]);
        ed.toggle_round();
        assert!(ed.scene().get(a).expect("box").round);
        ed.set_tool(Tool::Rect);
        drag(&mut ed, at(0.0, 300.0), at(80.0, 360.0));
        assert!(ed.scene().elements.last().expect("new box").round);
        ed.set_tool(Tool::Ellipse);
        drag(&mut ed, at(0.0, 400.0), at(80.0, 460.0));
        assert!(!ed.scene().elements.last().expect("ellipse").round);
    }

    #[test]
    fn outlines_are_found_for_every_box_kind() {
        let at_x = |kind, toward: Pt| {
            let e = Element {
                kind,
                w: 100.0,
                h: 60.0,
                ..Element::default()
            };
            e.boundary_toward(toward)
        };
        assert_eq!(at_x(Kind::Rect, at(500.0, 30.0)), at(100.0, 30.0));
        assert_eq!(at_x(Kind::Rect, at(50.0, -500.0)), at(50.0, 0.0));
        assert_eq!(at_x(Kind::Ellipse, at(500.0, 30.0)), at(100.0, 30.0));
        assert_eq!(at_x(Kind::Diamond, at(50.0, 500.0)), at(50.0, 60.0));
        let diagonal = at_x(Kind::Diamond, at(500.0, 500.0));
        assert!((diagonal.x - 50.0).abs() / 50.0 + (diagonal.y - 30.0).abs() / 30.0 - 1.0 < 1e-3);
        // From the very centre there is no direction: stay at the centre.
        assert_eq!(at_x(Kind::Rect, at(50.0, 30.0)), at(50.0, 30.0));
    }
}
