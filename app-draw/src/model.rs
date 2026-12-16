//! The scene: a z-ordered list of elements, plus whatever a newer ksic wrote that
//! this one does not understand, kept so saving never loses it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use crate::geom::{Pt, Rect, dist_to_polyline, dist_to_segment, rotate_point, round1, round2};
use crate::index::Index;

pub type Id = u32;

/// Colours by index. In the file they are these hex values on a white page; the app
/// maps index 0 (ink) to the theme foreground so a dark theme stays readable.
pub const PALETTE: [&str; 14] = [
    "#1e1e1e", "#e03131", "#f08c00", "#2f9e44", "#1971c2", "#9c36b5", "#f59f00", "#74b816",
    "#0c8599", "#15aabf", "#d6336c", "#795548", "#868e96", "none",
];
/// Palette index that means no paint (stroke or background).
pub const TRANSPARENT: u8 = 13;
/// Stroke widths by size index.
pub const STROKE: [f32; 3] = [1.5, 3.0, 5.0];
/// Text sizes by size index.
pub const FONT: [f32; 3] = [16.0, 22.0, 32.0];
/// Alpha of a filled shape's colour.
pub const FILL_ALPHA: f32 = 0.15;

const COORD_LIMIT: f32 = 1.0e6;
const MAX_TEXT_CHARS: usize = 10_000;
const MAX_POINTS: usize = 100_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Rect,
    Ellipse,
    Diamond,
    Line,
    Arrow,
    Path,
    Text,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl Dash {
    pub fn is_solid(&self) -> bool {
        *self == Dash::Solid
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FillStyle {
    Hatch,
    CrossHatch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowType {
    #[default]
    Straight,
    Curved,
    Elbow,
}

impl ArrowType {
    pub fn is_straight(&self) -> bool {
        *self == ArrowType::Straight
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArrowHead {
    None,
    Arrow,
    Triangle,
    Dot,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontFamily {
    Sans,
    Mono,
    Serif,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Text sizes S, M, L, XL for the explicit `text_size` field.
pub const TEXT_SIZES: [f32; 4] = [16.0, 22.0, 32.0, 48.0];
pub const HATCH_SPACING: f32 = 12.0;

/// One thing on the page. Flat on purpose: it is the JSON in the file, and a field a
/// kind does not use is simply absent.
///
/// Boxes (`rect`, `ellipse`, `diamond`) and `text` use `x y w h` (text: `x y`, its size
/// follows from `text` and `size`); `line`, `arrow` and `path` use `pts`, absolute.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub id: Id,
    pub kind: Kind,
    #[serde(skip_serializing_if = "is_zero", serialize_with = "ser_round")]
    pub x: f32,
    #[serde(skip_serializing_if = "is_zero", serialize_with = "ser_round")]
    pub y: f32,
    #[serde(skip_serializing_if = "is_zero", serialize_with = "ser_round")]
    pub w: f32,
    #[serde(skip_serializing_if = "is_zero", serialize_with = "ser_round")]
    pub h: f32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pts: Vec<Pt>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// Index into [`PALETTE`].
    pub color: u8,
    /// Index into [`STROKE`] and [`FONT`].
    pub size: u8,
    #[serde(skip_serializing_if = "is_false")]
    pub fill: bool,
    /// A box with rounded corners.
    #[serde(skip_serializing_if = "is_false")]
    pub round: bool,
    /// An arrow starts at this shape and follows it when it moves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Id>,
    /// An arrow ends at this shape and follows it when it moves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<Id>,
    /// Elements with the same group select, move and delete together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<Id>,
    /// Stroke colour index (falls back to `color`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke: Option<u8>,
    /// Fill/background colour index (falls back to the stroke colour).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<u8>,
    /// Stroke pattern; solid is omitted.
    #[serde(skip_serializing_if = "Dash::is_solid")]
    pub dash: Dash,
    /// Opacity 0-100 in steps of 10; 100 is omitted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<u8>,
    /// Hatch or cross-hatch fill; absent with `fill` is solid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill_style: Option<FillStyle>,
    /// Arrowheads; absent means none at the start and an open arrow at the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_start: Option<ArrowHead>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_end: Option<ArrowHead>,
    /// Straight, curved or elbow arrow; straight is omitted.
    #[serde(skip_serializing_if = "ArrowType::is_straight")]
    pub arrow_type: ArrowType,
    /// The quadratic control point of a curved arrow, if dragged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bend: Option<Pt>,
    /// Text family; absent is sans (the UI font).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<FontFamily>,
    /// Text alignment; absent keeps the old behaviour (labels centred, text left).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_align: Option<TextAlign>,
    /// Text size scale S/M/L/XL; absent uses the legacy `size` index.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_size: Option<u8>,
    /// Rotation in radians (0.01 precision) of boxes and text about their centre.
    #[serde(skip_serializing_if = "is_zero", serialize_with = "ser_round2")]
    pub angle: f32,
    /// Fields a newer ksic added; written back untouched.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn ser_round<S: serde::Serializer>(v: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f32(round1(*v))
}

fn ser_round2<S: serde::Serializer>(v: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f32(round2(*v))
}

/// The size of `text` at `font` pixels, estimated: a pure crate has no font metrics.
/// The painter shapes real text; this only sizes selection boxes and the page.
pub fn text_size(text: &str, font: f32) -> (f32, f32) {
    let lines = text.split('\n');
    let count = lines.clone().count().max(1);
    let widest = lines.map(|l| l.chars().count()).max().unwrap_or(0).max(1);
    (widest as f32 * font * 0.56, count as f32 * font * 1.25)
}

/// Wrap `text` to `max_width` using the same character estimate as [`text_size`].
pub fn wrapped_lines(text: &str, font: f32, max_width: f32) -> Vec<String> {
    let char_w = (font * 0.56).max(1.0);
    let max_chars = ((max_width / char_w).floor() as usize).max(1);
    let mut out = Vec::new();
    for raw in text.split('\n') {
        if raw.chars().count() <= max_chars {
            out.push(raw.to_owned());
            continue;
        }
        let mut line = String::new();
        let mut len = 0usize;
        for word in raw.split_whitespace() {
            let word_len = word.chars().count();
            if len > 0 && len + 1 + word_len > max_chars {
                out.push(std::mem::take(&mut line));
                len = 0;
            }
            if word_len > max_chars && len == 0 {
                let mut chunk = String::new();
                for c in word.chars() {
                    chunk.push(c);
                    if chunk.chars().count() >= max_chars {
                        out.push(std::mem::take(&mut chunk));
                    }
                }
                line = chunk;
                len = line.chars().count();
            } else {
                if len > 0 {
                    line.push(' ');
                    len += 1;
                }
                line.push_str(word);
                len += word_len;
            }
        }
        out.push(line);
    }
    out
}

impl Element {
    pub fn stroke(&self) -> f32 {
        STROKE[usize::from(self.size).min(STROKE.len() - 1)]
    }

    pub fn stroke_index(&self) -> u8 {
        self.stroke.unwrap_or(self.color)
    }

    pub fn bg_index(&self) -> u8 {
        self.bg.unwrap_or(self.stroke_index())
    }

    pub fn opacity_alpha(&self) -> f32 {
        f32::from(self.opacity.unwrap_or(100)) / 100.0
    }

    pub fn dash_pattern(&self) -> Option<(f32, f32)> {
        let w = self.stroke();
        match self.dash {
            Dash::Solid => None,
            Dash::Dashed => Some((w * 4.0, w * 3.0)),
            Dash::Dotted => Some((w, w * 2.0)),
        }
    }

    pub fn head_start_kind(&self) -> ArrowHead {
        self.head_start.unwrap_or(ArrowHead::None)
    }

    pub fn head_end_kind(&self) -> ArrowHead {
        self.head_end.unwrap_or(ArrowHead::Arrow)
    }

    pub fn font(&self) -> f32 {
        if let Some(size) = self.text_size {
            TEXT_SIZES[usize::from(size).min(TEXT_SIZES.len() - 1)]
        } else {
            FONT[usize::from(self.size).min(FONT.len() - 1)]
        }
    }

    pub fn is_hatched(&self) -> bool {
        self.fill
            && matches!(
                self.fill_style,
                Some(FillStyle::Hatch | FillStyle::CrossHatch)
            )
    }

    pub fn is_boxy(&self) -> bool {
        matches!(self.kind, Kind::Rect | Kind::Ellipse | Kind::Diamond)
    }

    /// Made of points, not a box.
    pub fn is_points(&self) -> bool {
        matches!(self.kind, Kind::Line | Kind::Arrow | Kind::Path)
    }

    pub fn rotates(&self) -> bool {
        self.angle.abs() > 1e-4 && (self.is_boxy() || self.kind == Kind::Text)
    }

    /// Bounds before rotation (the local frame for resize and the SVG markup).
    pub fn local_bounds(&self) -> Rect {
        match self.kind {
            Kind::Rect | Kind::Ellipse | Kind::Diamond => Rect::new(self.x, self.y, self.w, self.h),
            Kind::Text => {
                let (w, h) = text_size(&self.text, self.font());
                Rect::new(self.x, self.y, w, h)
            }
            Kind::Line | Kind::Arrow | Kind::Path => Rect::from_points(&self.arrow_points()),
        }
    }

    /// Bounds after rotation: the axis-aligned box around the rotated shape.
    pub fn bounds(&self) -> Rect {
        let b = self.local_bounds();
        if !self.rotates() {
            return b;
        }
        let c = b.center();
        let corners = [
            Pt::new(b.x, b.y),
            Pt::new(b.right(), b.y),
            Pt::new(b.right(), b.bottom()),
            Pt::new(b.x, b.bottom()),
        ]
        .map(|p| rotate_point(p, c, self.angle));
        Rect::from_points(&corners)
    }

    /// `bounds` grown by half the stroke: what the element actually paints.
    pub fn painted_bounds(&self) -> Rect {
        let half = if self.kind == Kind::Text {
            0.0
        } else {
            self.stroke() / 2.0
        };
        self.bounds().inflate(half)
    }

    /// Corner radius of a rounded box, in scene units.
    pub fn corner_radius(&self) -> f32 {
        if self.round && self.kind == Kind::Rect {
            (self.w.min(self.h) * 0.2).min(16.0)
        } else {
            0.0
        }
    }

    /// Does a closed shape carry text, which makes it pickable from inside?
    pub fn has_label(&self) -> bool {
        self.is_boxy() && !self.text.is_empty()
    }

    pub fn has_arrow_label(&self) -> bool {
        self.kind == Kind::Arrow && !self.text.is_empty()
    }

    /// The actual path points of an arrow (curved sampled, elbow bends, straight as is).
    pub fn arrow_points(&self) -> Vec<Pt> {
        if self.kind != Kind::Arrow || self.arrow_type == ArrowType::Straight || self.pts.len() < 2
        {
            return self.pts.clone();
        }
        match self.arrow_type {
            ArrowType::Straight => self.pts.clone(),
            ArrowType::Curved => {
                let start = self.pts[0];
                let end = self.pts[self.pts.len() - 1];
                let ctrl = self.curved_control().unwrap_or(start);
                let mut out = Vec::with_capacity(33);
                for k in 0..=32 {
                    let t = k as f32 / 32.0;
                    let u = 1.0 - t;
                    out.push(Pt::new(
                        u * u * start.x + 2.0 * u * t * ctrl.x + t * t * end.x,
                        u * u * start.y + 2.0 * u * t * ctrl.y + t * t * end.y,
                    ));
                }
                out
            }
            ArrowType::Elbow => {
                let start = self.pts[0];
                let end = self.pts[self.pts.len() - 1];
                let (dx, dy) = ((end.x - start.x).abs(), (end.y - start.y).abs());
                if dx >= dy {
                    let mid = (start.x + end.x) / 2.0;
                    vec![start, Pt::new(mid, start.y), Pt::new(mid, end.y), end]
                } else {
                    let mid = (start.y + end.y) / 2.0;
                    vec![start, Pt::new(start.x, mid), Pt::new(end.x, mid), end]
                }
            }
        }
    }

    pub fn curved_control(&self) -> Option<Pt> {
        if self.kind != Kind::Arrow || self.arrow_type != ArrowType::Curved || self.pts.len() < 2 {
            return None;
        }
        if let Some(bend) = self.bend {
            return Some(bend);
        }
        let start = self.pts[0];
        let end = self.pts[self.pts.len() - 1];
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let mid = Pt::new((start.x + end.x) / 2.0, (start.y + end.y) / 2.0);
        let len = dx.hypot(dy);
        let off = if len > 0.0 { len * 0.18 } else { 0.0 };
        Some(Pt::new(
            mid.x - dy / len.max(1e-6) * off,
            mid.y + dx / len.max(1e-6) * off,
        ))
    }

    /// Where an arrow label sits: the midpoint along the polyline.
    pub fn label_point(&self) -> Pt {
        if self.kind == Kind::Arrow && self.pts.len() >= 2 {
            let points = self.arrow_points();
            let total: f32 = points.windows(2).map(|w| w[0].dist(w[1])).sum();
            if total > 0.0 {
                let mut walked = 0.0;
                for w in points.windows(2) {
                    let d = w[0].dist(w[1]);
                    if walked + d >= total / 2.0 {
                        let t = if d > 0.0 {
                            (total / 2.0 - walked) / d
                        } else {
                            0.0
                        };
                        return Pt::new(
                            w[0].x + (w[1].x - w[0].x) * t,
                            w[0].y + (w[1].y - w[0].y) * t,
                        );
                    }
                    walked += d;
                }
            }
        }
        self.bounds().center()
    }

    /// Where a straight line from the centre of this box towards `p` leaves its outline.
    pub fn boundary_toward(&self, p: Pt) -> Pt {
        let b = self.local_bounds();
        let c = b.center();
        let local_p = if self.rotates() {
            rotate_point(p, c, -self.angle)
        } else {
            p
        };
        let (dx, dy) = (local_p.x - c.x, local_p.y - c.y);
        if (dx == 0.0 && dy == 0.0) || b.w <= 0.0 || b.h <= 0.0 {
            return c;
        }
        let (rx, ry) = (b.w / 2.0, b.h / 2.0);
        let t = match self.kind {
            Kind::Ellipse => 1.0 / ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt(),
            Kind::Diamond => 1.0 / (dx.abs() / rx + dy.abs() / ry),
            _ => (rx / dx.abs()).min(ry / dy.abs()),
        };
        let out = Pt::new(c.x + dx * t, c.y + dy * t);
        if self.rotates() {
            rotate_point(out, c, self.angle)
        } else {
            out
        }
    }

    pub fn translated(&self, dx: f32, dy: f32) -> Element {
        let mut e = self.clone();
        e.x += dx;
        e.y += dy;
        for p in &mut e.pts {
            p.x += dx;
            p.y += dy;
        }
        if let Some(bend) = &mut e.bend {
            bend.x += dx;
            bend.y += dy;
        }
        e
    }

    /// Does a click at `p` pick this element? `tol` is the slop in scene units.
    pub fn hit(&self, p: Pt, tol: f32) -> bool {
        let slop = tol + self.stroke() / 2.0;
        let outer = self.bounds();
        // Keeps hit-testing inside the bounds the spatial index knows about (the
        // ellipse distance estimate below is loose for very flat ellipses).
        if !outer.inflate(slop).contains(p) {
            return false;
        }
        let b = self.local_bounds();
        let p = if self.rotates() {
            rotate_point(p, b.center(), -self.angle)
        } else {
            p
        };
        match self.kind {
            Kind::Text => b.inflate(tol).contains(p),
            Kind::Line | Kind::Arrow | Kind::Path => {
                dist_to_polyline(p, &self.arrow_points()) <= slop
            }
            Kind::Rect => {
                b.inflate(slop).contains(p)
                    && (self.fill || self.has_label() || !b.inflate(-slop).contains(p))
            }
            Kind::Ellipse => {
                let (rx, ry) = (b.w / 2.0, b.h / 2.0);
                if rx <= 0.0 || ry <= 0.0 {
                    return b.inflate(slop).contains(p);
                }
                let c = b.center();
                let n = (((p.x - c.x) / rx).powi(2) + ((p.y - c.y) / ry).powi(2)).sqrt();
                let radius = rx.min(ry);
                if self.fill || self.has_label() {
                    (n - 1.0) * radius <= slop
                } else {
                    (n - 1.0).abs() * radius <= slop
                }
            }
            Kind::Diamond => {
                let c = b.center();
                let corners = [
                    Pt::new(c.x, b.y),
                    Pt::new(b.right(), c.y),
                    Pt::new(c.x, b.bottom()),
                    Pt::new(b.x, c.y),
                ];
                let edge = (0..4)
                    .map(|i| dist_to_segment(p, corners[i], corners[(i + 1) % 4]))
                    .fold(f32::INFINITY, f32::min);
                if self.fill || self.has_label() {
                    let (rx, ry) = (b.w / 2.0, b.h / 2.0);
                    let inside = rx > 0.0
                        && ry > 0.0
                        && (p.x - c.x).abs() / rx + (p.y - c.y).abs() / ry <= 1.0;
                    inside || edge <= slop
                } else {
                    edge <= slop
                }
            }
        }
    }

    /// Repair what a hand-edited or damaged file can hold. `None` means the element
    /// cannot be drawn at all; the caller keeps its raw JSON instead of dropping it.
    pub(crate) fn sanitized(mut self) -> Option<Element> {
        let clean = |v: &mut f32| {
            *v = if v.is_finite() {
                v.clamp(-COORD_LIMIT, COORD_LIMIT)
            } else {
                0.0
            };
        };
        for v in [&mut self.x, &mut self.y, &mut self.w, &mut self.h] {
            clean(v);
        }
        // A negative size is the same box with the origin on the other side.
        if self.w < 0.0 {
            self.x += self.w;
            self.w = -self.w;
        }
        if self.h < 0.0 {
            self.y += self.h;
            self.h = -self.h;
        }
        self.pts.truncate(MAX_POINTS);
        for p in &mut self.pts {
            clean(&mut p.x);
            clean(&mut p.y);
        }
        self.color = self.color.min(PALETTE.len() as u8 - 1);
        if let Some(stroke) = &mut self.stroke {
            *stroke = (*stroke).min(PALETTE.len() as u8 - 1);
        }
        if let Some(bg) = &mut self.bg {
            *bg = (*bg).min(PALETTE.len() as u8 - 1);
        }
        if let Some(opacity) = &mut self.opacity {
            let step = (*opacity).min(100) / 10 * 10;
            *opacity = step;
        }
        if let Some(size) = &mut self.text_size {
            *size = (*size).min(TEXT_SIZES.len() as u8 - 1);
        }
        if let Some(bend) = &mut self.bend {
            clean(&mut bend.x);
            clean(&mut bend.y);
        }
        if self.is_boxy() || self.kind == Kind::Text {
            self.angle = if self.angle.is_finite() {
                round2(self.angle).clamp(-100.0, 100.0)
            } else {
                0.0
            };
        } else {
            self.angle = 0.0;
        }
        self.size = self.size.min(STROKE.len() as u8 - 1);
        if self.text.chars().count() > MAX_TEXT_CHARS {
            self.text = self.text.chars().take(MAX_TEXT_CHARS).collect();
        }
        let drawable = match self.kind {
            Kind::Line | Kind::Arrow => self.pts.len() >= 2,
            Kind::Path => !self.pts.is_empty(),
            Kind::Text | Kind::Rect | Kind::Ellipse | Kind::Diamond => true,
        };
        drawable.then_some(self)
    }
}

/// The scene's elements in z-order, back to front. Cloning is O(1) and shares the
/// spatial index; any mutable access takes a fresh copy for this value and marks the
/// index stale, leaving earlier clones (paint snapshots, undo history) valid.
pub struct Elements {
    items: Arc<Vec<Arc<Element>>>,
    cache: Arc<Mutex<IndexState>>,
}

#[derive(Debug, Default)]
struct IndexState {
    dirty: bool,
    index: Option<Index>,
}

impl Default for Elements {
    fn default() -> Self {
        Self::from(Vec::new())
    }
}

impl Clone for Elements {
    fn clone(&self) -> Self {
        Self {
            items: Arc::clone(&self.items),
            cache: Arc::clone(&self.cache),
        }
    }
}

impl fmt::Debug for Elements {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.items.iter()).finish()
    }
}

impl From<Vec<Arc<Element>>> for Elements {
    fn from(items: Vec<Arc<Element>>) -> Self {
        Self {
            items: Arc::new(items),
            cache: Arc::new(Mutex::new(IndexState {
                dirty: true,
                index: None,
            })),
        }
    }
}

impl Deref for Elements {
    type Target = Vec<Arc<Element>>;
    fn deref(&self) -> &Self::Target {
        &self.items
    }
}

impl DerefMut for Elements {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.cache = Arc::new(Mutex::new(IndexState {
            dirty: true,
            index: None,
        }));
        Arc::make_mut(&mut self.items)
    }
}

impl<'a> IntoIterator for &'a Elements {
    type Item = &'a Arc<Element>;
    type IntoIter = std::slice::Iter<'a, Arc<Element>>;
    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a> IntoIterator for &'a mut Elements {
    type Item = &'a mut Arc<Element>;
    type IntoIter = std::slice::IterMut<'a, Arc<Element>>;
    fn into_iter(self) -> Self::IntoIter {
        self.deref_mut().iter_mut()
    }
}

impl IntoIterator for Elements {
    type Item = Arc<Element>;
    type IntoIter = std::vec::IntoIter<Arc<Element>>;
    fn into_iter(self) -> Self::IntoIter {
        match Arc::try_unwrap(self.items) {
            Ok(items) => items.into_iter(),
            Err(items) => (*items).clone().into_iter(),
        }
    }
}

impl Elements {
    /// Indices of elements whose painted bounds intersect `rect`, in z-order.
    pub fn query(&self, rect: &Rect) -> Vec<usize> {
        let mut guard = match self.cache.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if guard.dirty || guard.index.is_none() {
            guard.index = Some(Index::build(&self.items));
            guard.dirty = false;
        }
        guard
            .index
            .as_ref()
            .map(|idx| idx.query(rect))
            .unwrap_or_default()
    }
}

/// The page. `elements` is z-order, back to front.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub elements: Elements,
    /// Elements of kinds this build does not know, written back after the known ones.
    // shortcut: they lose their z-position relative to known elements, upgrade when a
    // second schema version exists.
    unknown: Vec<Value>,
    /// Top-level fields this build does not know.
    extra: Map<String, Value>,
    /// Show the dot grid and snap to 20-unit steps; omitted when false.
    pub grid: bool,
    /// Canvas background: 0 follows the app theme, 1 white, 2 paper, 3 dark. Omitted when 0.
    pub page: u8,
    next: Id,
}

/// The schema version this build reads and writes.
pub const SCHEMA: u64 = 1;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SceneError {
    #[error("this drawing was made by a newer version of ksic (format {0})")]
    TooNew(u64),
    #[error("the drawing data is damaged: {0}")]
    Damaged(String),
}

#[derive(Serialize)]
#[serde(untagged)]
enum Out<'a> {
    Known(&'a Element),
    Other(&'a Value),
}

#[derive(Serialize)]
struct Wire<'a> {
    v: u64,
    #[serde(skip_serializing_if = "is_false")]
    grid: bool,
    #[serde(skip_serializing_if = "is_zero_u8")]
    page: u8,
    #[serde(flatten)]
    extra: &'a Map<String, Value>,
    elements: Vec<Out<'a>>,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add on top; the element gets a fresh id.
    pub fn add(&mut self, mut e: Element) -> Id {
        self.next = self.next.max(1);
        e.id = self.next;
        self.next += 1;
        let id = e.id;
        self.elements.push(Arc::new(e));
        id
    }

    pub fn index_of(&self, id: Id) -> Option<usize> {
        self.elements.iter().position(|e| e.id == id)
    }

    pub fn get(&self, id: Id) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id).map(|e| &**e)
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn remove(&mut self, ids: &BTreeSet<Id>) {
        self.elements.retain(|e| !ids.contains(&e.id));
    }

    /// Indices of elements whose painted bounds intersect `rect`, in z-order.
    pub fn query(&self, rect: &Rect) -> Vec<usize> {
        self.elements.query(rect)
    }

    /// Visible candidates for painting or selection inside `rect`, in z-order.
    pub fn visible(&self, rect: &Rect) -> Vec<usize> {
        self.elements.query(rect)
    }

    /// The topmost element under `p`.
    pub fn hit(&self, p: Pt, tol: f32) -> Option<Id> {
        let near = Rect::new(p.x - tol, p.y - tol, 2.0 * tol, 2.0 * tol);
        self.elements
            .query(&near)
            .into_iter()
            .rev()
            .find(|&i| self.elements[i].hit(p, tol))
            .map(|i| self.elements[i].id)
    }

    /// What the page holds, strokes included; `None` when empty.
    pub fn bounds(&self) -> Option<Rect> {
        self.elements
            .iter()
            .map(|e| e.painted_bounds())
            .reduce(|a, b| a.union(&b))
    }

    /// The compact JSON stored in the file, with `<`, `>` and `&` escaped so it can sit
    /// inside an XML element as it is.
    pub fn to_json(&self) -> String {
        let elements = self
            .elements
            .iter()
            .filter(|e| e.kind != Kind::Text || !e.text.is_empty())
            .map(|e| Out::Known(e))
            .chain(self.unknown.iter().map(Out::Other))
            .collect();
        let wire = Wire {
            v: SCHEMA,
            grid: self.grid,
            page: self.page,
            extra: &self.extra,
            elements,
        };
        // Serialising plain data to a String cannot fail.
        serde_json::to_string(&wire)
            .unwrap_or_default()
            .replace('&', "\\u0026")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
    }

    pub fn from_json(json: &str) -> Result<Scene, SceneError> {
        // Elements are parsed one at a time from their raw text. A generic JSON tree of a
        // large drawing takes tens of megabytes the allocator then keeps.
        let damaged = |e: serde_json::Error| SceneError::Damaged(e.to_string());
        let mut root: BTreeMap<String, &RawValue> = serde_json::from_str(json)
            .map_err(|_| SceneError::Damaged("not an object".to_owned()))?;
        let version = match root.remove("v") {
            Some(raw) => serde_json::from_str::<u64>(raw.get()).unwrap_or(1),
            None => 1,
        };
        if version > SCHEMA {
            return Err(SceneError::TooNew(version));
        }
        let grid = match root.remove("grid") {
            Some(raw) => serde_json::from_str::<bool>(raw.get()).unwrap_or(false),
            None => false,
        };
        let page = match root.remove("page") {
            Some(raw) => serde_json::from_str::<u8>(raw.get())
                .ok()
                .filter(|p| *p <= 3)
                .unwrap_or(0),
            None => 0,
        };
        let raw: Vec<&RawValue> = match root.remove("elements") {
            Some(list) => serde_json::from_str(list.get())
                .map_err(|_| SceneError::Damaged("elements is not a list".to_owned()))?,
            None => Vec::new(),
        };
        let mut extra = Map::new();
        for (key, value) in root {
            extra.insert(key, serde_json::from_str(value.get()).map_err(damaged)?);
        }
        let mut scene = Scene {
            extra,
            grid,
            page,
            ..Scene::default()
        };
        let mut seen = BTreeSet::new();
        let mut highest: Id = 0;
        for item in raw {
            // By reference: cloning every value doubled the memory a big file needs while loading.
            let parsed = serde_json::from_str::<Element>(item.get()).ok();
            // An empty text box is an editing leftover with nothing to keep.
            if parsed
                .as_ref()
                .is_some_and(|e| e.kind == Kind::Text && e.text.is_empty())
            {
                continue;
            }
            match parsed.and_then(Element::sanitized) {
                Some(mut e) => {
                    // A repeated or zero id would make selection ambiguous.
                    if e.id == 0 || !seen.insert(e.id) {
                        e.id = 0;
                    }
                    highest = highest.max(e.id);
                    scene.elements.push(Arc::new(e));
                }
                None => {
                    // Kept as it was written, so a newer ksic's element survives a save.
                    let Ok(value) = serde_json::from_str::<Value>(item.get()) else {
                        continue;
                    };
                    if let Some(id) = value.get("id").and_then(Value::as_u64) {
                        highest = highest.max(id.min(u64::from(Id::MAX / 2)) as Id);
                    }
                    scene.unknown.push(value);
                }
            }
        }
        scene.next = highest + 1;
        for e in &mut scene.elements {
            if e.id == 0 {
                let id = scene.next;
                scene.next += 1;
                Arc::make_mut(e).id = id;
            }
        }
        Ok(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Element {
        Element {
            kind: Kind::Rect,
            x,
            y,
            w,
            h,
            ..Element::default()
        }
    }

    #[test]
    fn the_page_background_round_trips_and_defaults_to_the_theme() {
        let mut scene = Scene::new();
        assert!(!scene.to_json().contains("page"));
        scene.page = 2;
        assert_eq!(Scene::from_json(&scene.to_json()).expect("parse").page, 2);
        assert_eq!(Scene::from_json(r#"{"page":9}"#).expect("parse").page, 0);
    }

    #[test]
    fn json_round_trip_and_xml_safety() {
        let mut scene = Scene::new();
        scene.add(rect(1.0, 2.0, 30.0, 40.0));
        scene.add(Element {
            kind: Kind::Text,
            text: "a <b> & </metadata>".to_owned(),
            ..Element::default()
        });
        let json = scene.to_json();
        assert!(!json.contains('<') && !json.contains('>') && !json.contains('&'));
        let back = Scene::from_json(&json).expect("parses");
        assert_eq!(back.elements.len(), 2);
        assert_eq!(back.elements[1].text, "a <b> & </metadata>");
        assert_eq!(*back.elements[0], *scene.elements[0]);
    }

    #[test]
    fn unknown_kinds_and_fields_survive() {
        let json = r#"{"v":1,"theme":"x","elements":[
            {"id":4,"kind":"hologram","depth":9},
            {"id":2,"kind":"rect","x":1,"y":1,"w":5,"h":5,"glow":true}]}"#;
        let scene = Scene::from_json(json).expect("parses");
        assert_eq!(scene.elements.len(), 1);
        let out = scene.to_json();
        assert!(out.contains("hologram") && out.contains("glow") && out.contains("theme"));
        // New ids never collide with an id held by an element we cannot draw.
        let mut scene = scene;
        assert!(scene.add(rect(0.0, 0.0, 1.0, 1.0)) > 4);
    }

    #[test]
    fn newer_schema_is_refused() {
        assert_eq!(
            Scene::from_json(r#"{"v":2,"elements":[]}"#).expect_err("too new"),
            SceneError::TooNew(2)
        );
    }

    #[test]
    fn damaged_input_is_an_error_not_a_panic() {
        assert!(Scene::from_json("nope").is_err());
        assert!(Scene::from_json("[]").is_err());
        assert!(Scene::from_json(r#"{"elements":3}"#).is_err());
    }

    #[test]
    fn hostile_numbers_are_clamped_and_ids_repaired() {
        let json = r#"{"elements":[
            {"id":1,"kind":"rect","x":1e30,"y":-5,"w":-10,"h":4},
            {"id":1,"kind":"rect","w":3,"h":3},
            {"id":0,"kind":"line","pts":[[0,0]]}]}"#;
        let scene = Scene::from_json(json).expect("parses");
        // The one-point line cannot be drawn; it is kept raw instead.
        assert_eq!(scene.elements.len(), 2);
        assert_ne!(scene.elements[0].id, scene.elements[1].id);
        assert!(scene.elements[0].x <= COORD_LIMIT);
        assert!(scene.elements[0].w >= 0.0);
        assert!(scene.to_json().contains("\"line\""));
    }

    #[test]
    fn hit_testing() {
        let mut open = rect(0.0, 0.0, 100.0, 100.0);
        assert!(open.hit(Pt::new(0.0, 50.0), 3.0), "outline");
        assert!(!open.hit(Pt::new(50.0, 50.0), 3.0), "empty inside");
        open.fill = true;
        assert!(open.hit(Pt::new(50.0, 50.0), 3.0), "filled inside");
        assert!(!open.hit(Pt::new(120.0, 50.0), 3.0));

        let ellipse = Element {
            kind: Kind::Ellipse,
            w: 100.0,
            h: 60.0,
            ..Element::default()
        };
        assert!(ellipse.hit(Pt::new(100.0, 30.0), 3.0));
        assert!(
            !ellipse.hit(Pt::new(98.0, 5.0), 3.0),
            "bounding-box corner is outside"
        );

        let diamond = Element {
            kind: Kind::Diamond,
            w: 100.0,
            h: 100.0,
            ..Element::default()
        };
        assert!(diamond.hit(Pt::new(50.0, 0.0), 2.0));
        assert!(!diamond.hit(Pt::new(5.0, 5.0), 2.0));

        let line = Element {
            kind: Kind::Line,
            pts: vec![Pt::new(0.0, 0.0), Pt::new(100.0, 0.0)],
            ..Element::default()
        };
        assert!(line.hit(Pt::new(50.0, 3.0), 3.0));
        assert!(!line.hit(Pt::new(50.0, 20.0), 3.0));
    }

    #[test]
    fn topmost_wins() {
        let mut scene = Scene::new();
        let mut a = rect(0.0, 0.0, 50.0, 50.0);
        a.fill = true;
        let mut b = a.clone();
        b.fill = true;
        let _bottom = scene.add(a);
        let top = scene.add(b);
        assert_eq!(scene.hit(Pt::new(25.0, 25.0), 2.0), Some(top));
    }
}
