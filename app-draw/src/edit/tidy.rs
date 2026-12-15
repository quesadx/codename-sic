//! Keeping a diagram tidy: snapping while dragging, align and distribute, groups, and
//! ready-made shapes. All of it is plain scene editing; the file format only gains the
//! optional `group` field.

use super::*;

/// How close, in screen pixels, an edge must come to another's before it snaps.
const SNAP_PX: f32 = 6.0;
/// Only elements this many screen pixels around the dragged box suggest snap lines.
const SNAP_NEAR_PX: f32 = 512.0;

/// An alignment line shown while a drag is snapped, in scene units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    /// A vertical line at x = `at`; otherwise a horizontal one at y = `at`.
    pub vertical: bool,
    pub at: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    CenterX,
    Right,
    Top,
    CenterY,
    Bottom,
}

/// Ready-made groups of shapes, inserted at a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stencil {
    /// Flowchart start or end: a rounded box.
    Start,
    /// Flowchart step: a box.
    Step,
    /// Flowchart decision: a diamond.
    Decision,
    /// UML class: name, attributes and methods in three compartments.
    Class,
    /// UML actor: a stick figure.
    Actor,
}

impl Editor {
    /// The x and y lines (left, centre, right; top, middle, bottom) of every element
    /// that is not in `exclude`. Arrows are left out: they follow their shapes.
    pub fn snap_lines(&self, exclude: &BTreeSet<Id>, near: Rect) -> (Vec<f32>, Vec<f32>) {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        let scene = &self.doc.scene;
        for i in scene.query(&near) {
            let e = &scene.elements[i];
            if exclude.contains(&e.id) || e.kind == Kind::Arrow {
                continue;
            }
            let b = e.bounds();
            xs.extend([b.x, b.x + b.w / 2.0, b.right()]);
            ys.extend([b.y, b.y + b.h / 2.0, b.bottom()]);
        }
        (xs, ys)
    }

    /// The offset that brings one of `mine` onto the nearest of `lines`, if one is near.
    fn nearest(mine: [f32; 3], lines: &[f32], threshold: f32) -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32)> = None;
        for m in mine {
            for &line in lines {
                let d = line - m;
                if d.abs() <= threshold && best.is_none_or(|(b, _)| d.abs() < b.abs()) {
                    best = Some((d, line));
                }
            }
        }
        best
    }

    /// Snap a move of `start_box` by (`dx`, `dy`) to other elements' edges and centres,
    /// recording the guides. Returns the adjusted offset.
    pub(super) fn snap_move(&mut self, start_box: Rect, dx: f32, dy: f32, on: bool) -> (f32, f32) {
        self.guides.clear();
        if !on {
            return (dx, dy);
        }
        if self.doc.scene.grid {
            let x = ((start_box.x + dx) / GRID).round() * GRID;
            let y = ((start_box.y + dy) / GRID).round() * GRID;
            return (x - start_box.x, y - start_box.y);
        }
        let threshold = SNAP_PX / self.view.zoom;
        let near = Rect::new(start_box.x + dx, start_box.y + dy, start_box.w, start_box.h)
            .inflate(threshold + SNAP_NEAR_PX / self.view.zoom);
        let (xs, ys) = self.snap_lines(&self.selection, near);
        let b = start_box;
        let (mut dx, mut dy) = (dx, dy);
        if let Some((d, line)) = Self::nearest(
            [b.x + dx, b.x + b.w / 2.0 + dx, b.right() + dx],
            &xs,
            threshold,
        ) {
            dx += d;
            self.guides.push(Guide {
                vertical: true,
                at: line,
            });
        }
        if let Some((d, line)) = Self::nearest(
            [b.y + dy, b.y + b.h / 2.0 + dy, b.bottom() + dy],
            &ys,
            threshold,
        ) {
            dy += d;
            self.guides.push(Guide {
                vertical: false,
                at: line,
            });
        }
        (dx, dy)
    }

    /// Snap a dragged point (a resize handle, a line end, a new shape's corner) on the
    /// axes it moves along.
    pub(super) fn snap_point(
        &mut self,
        p: Pt,
        on_x: bool,
        on_y: bool,
        exclude: &BTreeSet<Id>,
        on: bool,
    ) -> Pt {
        self.guides.clear();
        if !on {
            return p;
        }
        if self.doc.scene.grid {
            let mut out = p;
            if on_x {
                out.x = (out.x / GRID).round() * GRID;
            }
            if on_y {
                out.y = (out.y / GRID).round() * GRID;
            }
            return out;
        }
        let threshold = SNAP_PX / self.view.zoom;
        let near = Rect::new(p.x, p.y, 0.0, 0.0).inflate(threshold + SNAP_NEAR_PX / self.view.zoom);
        let (xs, ys) = self.snap_lines(exclude, near);
        let mut out = p;
        if on_x && let Some((d, line)) = Self::nearest([p.x; 3], &xs, threshold) {
            out.x += d;
            self.guides.push(Guide {
                vertical: true,
                at: line,
            });
        }
        if on_y && let Some((d, line)) = Self::nearest([p.y; 3], &ys, threshold) {
            out.y += d;
            self.guides.push(Guide {
                vertical: false,
                at: line,
            });
        }
        out
    }

    /// Add whole groups to the selection when any member is in it.
    pub(super) fn expand_groups(&mut self) {
        let groups: BTreeSet<Id> = self
            .doc
            .scene
            .elements
            .iter()
            .filter(|e| self.selection.contains(&e.id))
            .filter_map(|e| e.group)
            .collect();
        if groups.is_empty() {
            return;
        }
        let members: Vec<Id> = self
            .doc
            .scene
            .elements
            .iter()
            .filter(|e| e.group.is_some_and(|g| groups.contains(&g)))
            .map(|e| e.id)
            .collect();
        self.selection.extend(members);
    }

    /// The selection as units that move as one: each group, or each loose element.
    /// Arrows are not units; they follow their shapes.
    fn selected_units(&self) -> Vec<(Vec<usize>, Rect)> {
        let mut units: Vec<(Option<Id>, Vec<usize>, Rect)> = Vec::new();
        for (i, e) in self.doc.scene.elements.iter().enumerate() {
            if !self.selection.contains(&e.id) || e.kind == Kind::Arrow {
                continue;
            }
            let b = e.bounds();
            match e
                .group
                .and_then(|g| units.iter_mut().find(|u| u.0 == Some(g)))
            {
                Some(unit) => {
                    unit.1.push(i);
                    unit.2 = unit.2.union(&b);
                }
                None => units.push((e.group, vec![i], b)),
            }
        }
        units
            .into_iter()
            .map(|(_, members, b)| (members, b))
            .collect()
    }

    fn shift_units(&mut self, shifts: Vec<(Vec<usize>, f32, f32)>) {
        self.doc.edit(|scene| {
            for (members, dx, dy) in shifts {
                for i in members {
                    scene.elements[i] = Arc::new(scene.elements[i].translated(dx, dy));
                }
            }
            reflow(scene);
        });
    }

    /// Line the selection up on one edge or centre of its own box.
    pub fn align(&mut self, how: Align) {
        let units = self.selected_units();
        if units.len() < 2 {
            return;
        }
        let whole = units
            .iter()
            .map(|(_, b)| *b)
            .reduce(|a, b| a.union(&b))
            .unwrap_or_default();
        let shifts = units
            .into_iter()
            .map(|(members, b)| {
                let (dx, dy) = match how {
                    Align::Left => (whole.x - b.x, 0.0),
                    Align::CenterX => (whole.center().x - b.center().x, 0.0),
                    Align::Right => (whole.right() - b.right(), 0.0),
                    Align::Top => (0.0, whole.y - b.y),
                    Align::CenterY => (0.0, whole.center().y - b.center().y),
                    Align::Bottom => (0.0, whole.bottom() - b.bottom()),
                };
                (members, dx, dy)
            })
            .collect();
        self.shift_units(shifts);
    }

    /// Spread three or more across their box with equal gaps; the outer two stay put.
    pub fn distribute(&mut self, horizontal: bool) {
        let mut units = self.selected_units();
        if units.len() < 3 {
            return;
        }
        // (start, length) of a box along the axis being spread.
        let span = |b: &Rect| if horizontal { (b.x, b.w) } else { (b.y, b.h) };
        units.sort_by(|a, b| span(&a.1).0.total_cmp(&span(&b.1).0));
        let first = span(&units[0].1).0;
        let (last_start, last_len) = span(&units[units.len() - 1].1);
        let filled: f32 = units.iter().map(|(_, b)| span(b).1).sum();
        let gap = (last_start + last_len - first - filled) / (units.len() - 1) as f32;
        let mut cursor = first;
        let shifts = units
            .into_iter()
            .map(|(members, b)| {
                let (start, length) = span(&b);
                let shift = cursor - start;
                cursor += length + gap;
                if horizontal {
                    (members, shift, 0.0)
                } else {
                    (members, 0.0, shift)
                }
            })
            .collect();
        self.shift_units(shifts);
    }

    /// Tie the selected elements together. One level: grouping groups merges them.
    // shortcut: no nested groups, upgrade when diagrams need to edit inside a group
    // without ungrouping it.
    pub fn group_selected(&mut self) {
        let ids: Vec<Id> = self
            .doc
            .scene
            .elements
            .iter()
            .filter(|e| self.selection.contains(&e.id))
            .map(|e| e.id)
            .collect();
        let Some(&id) = ids.iter().min() else {
            return;
        };
        if ids.len() < 2 {
            return;
        }
        self.restyle(|e| e.group = Some(id));
    }

    pub fn ungroup_selected(&mut self) {
        self.restyle(|e| e.group = None);
    }

    /// Insert a ready-made shape centred on `at`, as one selected group.
    pub fn insert_stencil(&mut self, stencil: Stencil, at: Pt) {
        let style = self.style;
        let mut ids = BTreeSet::new();
        let shape = |kind: Kind, x: f32, y: f32, w: f32, h: f32| Element {
            kind,
            x,
            y,
            w,
            h,
            color: style.color,
            size: style.size,
            ..Element::default()
        };
        let line = |a: Pt, b: Pt| Element {
            kind: Kind::Line,
            pts: vec![a, b],
            color: style.color,
            size: style.size,
            ..Element::default()
        };
        let label = |x: f32, y: f32, text: &str| Element {
            kind: Kind::Text,
            x,
            y,
            text: text.to_owned(),
            color: style.color,
            size: 0,
            ..Element::default()
        };
        let parts: Vec<Element> = match stencil {
            Stencil::Start => vec![Element {
                round: true,
                text: "Start".to_owned(),
                ..shape(Kind::Rect, at.x - 60.0, at.y - 25.0, 120.0, 50.0)
            }],
            Stencil::Step => vec![Element {
                text: "Step".to_owned(),
                ..shape(Kind::Rect, at.x - 70.0, at.y - 30.0, 140.0, 60.0)
            }],
            Stencil::Decision => vec![Element {
                text: "Decision?".to_owned(),
                ..shape(Kind::Diamond, at.x - 80.0, at.y - 45.0, 160.0, 90.0)
            }],
            Stencil::Class => {
                let (x, y) = (at.x - 90.0, at.y - 60.0);
                vec![
                    shape(Kind::Rect, x, y, 180.0, 120.0),
                    line(Pt::new(x, y + 36.0), Pt::new(x + 180.0, y + 36.0)),
                    line(Pt::new(x, y + 78.0), Pt::new(x + 180.0, y + 78.0)),
                    label(x + 8.0, y + 8.0, "ClassName"),
                    label(x + 8.0, y + 46.0, "- attribute: Type"),
                    label(x + 8.0, y + 88.0, "+ method(): Type"),
                ]
            }
            Stencil::Actor => {
                let (x, y) = (at.x - 30.0, at.y - 62.0);
                vec![
                    shape(Kind::Ellipse, x + 16.0, y, 28.0, 28.0),
                    line(Pt::new(x + 30.0, y + 28.0), Pt::new(x + 30.0, y + 66.0)),
                    line(Pt::new(x + 8.0, y + 40.0), Pt::new(x + 52.0, y + 40.0)),
                    line(Pt::new(x + 30.0, y + 66.0), Pt::new(x + 10.0, y + 98.0)),
                    line(Pt::new(x + 30.0, y + 66.0), Pt::new(x + 50.0, y + 98.0)),
                    label(x + 6.0, y + 104.0, "Actor"),
                ]
            }
        };
        self.doc.edit(|scene| {
            for part in parts {
                ids.insert(scene.add(part));
            }
            if ids.len() > 1 {
                let group = ids.iter().next().copied();
                for e in &mut scene.elements {
                    if ids.contains(&e.id) {
                        Arc::make_mut(e).group = group;
                    }
                }
            }
        });
        self.selection = ids;
        self.tool = Tool::Select;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods {
        shift: false,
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

    fn boxed(ed: &mut Editor, x: f32, y: f32, w: f32, h: f32) -> Id {
        ed.set_tool(Tool::Rect);
        ed.pointer_down(at(x, y), NONE, 1);
        ed.pointer_move(at(x + w, y + h), NONE);
        ed.pointer_up(at(x + w, y + h), NONE);
        ed.scene().elements.last().expect("a box").id
    }

    fn drag(ed: &mut Editor, from: Pt, to: Pt, mods: Mods) {
        ed.pointer_down(from, mods, 1);
        ed.pointer_move(to, mods);
        ed.pointer_up(to, mods);
    }

    #[test]
    fn a_move_snaps_to_another_edge_and_shows_a_guide() {
        let mut ed = Editor::default();
        let _anchor = boxed(&mut ed, 0.0, 0.0, 100.0, 60.0);
        let mover = boxed(&mut ed, 300.0, 200.0, 100.0, 60.0);
        // Drag the mover so its left edge lands 3 units from the anchor's left edge.
        // Grabbed on its top edge, clear of the resize handles.
        ed.pointer_down(at(320.0, 200.0), NONE, 1);
        ed.pointer_move(at(23.0, 330.0), NONE);
        assert_eq!(
            ed.scene().get(mover).expect("box").x,
            0.0,
            "snapped to x = 0"
        );
        assert!(ed.guides.contains(&Guide {
            vertical: true,
            at: 0.0
        }));
        ed.pointer_up(at(23.0, 330.0), NONE);
        assert!(ed.guides.is_empty(), "guides go away with the drag");
    }

    #[test]
    fn holding_ctrl_turns_snapping_off() {
        let mut ed = Editor::default();
        boxed(&mut ed, 0.0, 0.0, 100.0, 60.0);
        let mover = boxed(&mut ed, 300.0, 200.0, 100.0, 60.0);
        drag(&mut ed, at(320.0, 200.0), at(23.0, 330.0), CTRL);
        assert_eq!(ed.scene().get(mover).expect("box").x, 3.0);
    }

    #[test]
    fn a_resize_snaps_the_edge_being_dragged() {
        let mut ed = Editor::default();
        boxed(&mut ed, 200.0, 0.0, 100.0, 60.0);
        let mover = boxed(&mut ed, 0.0, 200.0, 100.0, 60.0);
        // The east handle, dragged to 3 units short of the other box's left edge.
        drag(&mut ed, at(100.0, 230.0), at(197.0, 230.0), NONE);
        let b = ed.scene().get(mover).expect("box");
        assert_eq!(b.x + b.w, 200.0);
    }

    #[test]
    fn align_lines_up_and_treats_a_group_as_one() {
        let mut ed = Editor::default();
        let a = boxed(&mut ed, 0.0, 0.0, 40.0, 40.0);
        let b = boxed(&mut ed, 100.0, 50.0, 60.0, 40.0);
        let c = boxed(&mut ed, 300.0, 130.0, 20.0, 20.0);
        ed.select_all();
        ed.align(Align::Left);
        assert_eq!(ed.scene().get(b).expect("b").x, 0.0);
        assert_eq!(ed.scene().get(c).expect("c").x, 0.0);
        ed.align(Align::Bottom);
        let bottoms: Vec<f32> = [a, b, c]
            .iter()
            .map(|id| ed.scene().get(*id).expect("box").bounds().bottom())
            .collect();
        assert!(
            bottoms.iter().all(|y| (*y - 150.0).abs() < 0.01),
            "{bottoms:?}"
        );
        ed.align(Align::CenterX);
        let centres: Vec<f32> = [a, b, c]
            .iter()
            .map(|id| ed.scene().get(*id).expect("box").bounds().center().x)
            .collect();
        assert!(
            centres.windows(2).all(|w| (w[0] - w[1]).abs() < 0.01),
            "{centres:?}"
        );
    }

    #[test]
    fn distribute_makes_the_gaps_equal() {
        let mut ed = Editor::default();
        let a = boxed(&mut ed, 0.0, 0.0, 20.0, 20.0);
        let b = boxed(&mut ed, 30.0, 0.0, 40.0, 20.0);
        let c = boxed(&mut ed, 200.0, 0.0, 20.0, 20.0);
        ed.select_all();
        ed.distribute(true);
        let [ba, bb, bc] = [a, b, c].map(|id| ed.scene().get(id).expect("box").bounds());
        assert_eq!(ba.x, 0.0);
        assert_eq!(bc.right(), 220.0, "the outer two stay put");
        assert!(
            (bb.x - ba.right() - (bc.x - bb.right())).abs() < 0.01,
            "equal gaps"
        );
        // Fewer than three do nothing.
        let mut two = Editor::default();
        boxed(&mut two, 0.0, 0.0, 20.0, 20.0);
        boxed(&mut two, 90.0, 0.0, 20.0, 20.0);
        two.select_all();
        two.distribute(true);
        assert_eq!(two.scene().elements[1].x, 90.0);
    }

    #[test]
    fn a_group_selects_moves_and_deletes_as_one() {
        let mut ed = Editor::default();
        let a = boxed(&mut ed, 0.0, 0.0, 40.0, 40.0);
        let b = boxed(&mut ed, 100.0, 0.0, 40.0, 40.0);
        let loose = boxed(&mut ed, 300.0, 0.0, 40.0, 40.0);
        ed.selection = BTreeSet::from([a, b]);
        ed.key(
            "g",
            Mods {
                shift: true,
                ctrl: true,
                alt: false,
            },
        );
        ed.selection.clear();
        // Clicking one member selects both.
        ed.pointer_down(at(0.0, 20.0), NONE, 1);
        ed.pointer_up(at(0.0, 20.0), NONE);
        assert_eq!(ed.selection, BTreeSet::from([a, b]));
        // Dragging it moves both and leaves the loose box alone.
        drag(&mut ed, at(10.0, 0.0), at(10.0, 100.0), NONE);
        assert_eq!(ed.scene().get(a).expect("a").y, 100.0);
        assert_eq!(ed.scene().get(b).expect("b").y, 100.0);
        assert_eq!(ed.scene().get(loose).expect("loose").y, 0.0);
        // A copy is a group of its own.
        ed.duplicate_selected();
        let copies: Vec<&Arc<Element>> = ed
            .scene()
            .elements
            .iter()
            .filter(|e| e.id > loose)
            .collect();
        assert_eq!(copies.len(), 2);
        assert_eq!(copies[0].group, copies[1].group);
        assert_ne!(copies[0].group, ed.scene().get(a).expect("a").group);
        // Ungroup, then a click picks one alone.
        ed.selection = BTreeSet::from([a, b]);
        ed.ungroup_selected();
        ed.selection.clear();
        ed.pointer_down(at(0.0, 120.0), NONE, 1);
        ed.pointer_up(at(0.0, 120.0), NONE);
        assert_eq!(ed.selection, BTreeSet::from([a]));
    }

    #[test]
    fn deleting_one_member_of_a_group_deletes_all_of_it() {
        let mut ed = Editor::default();
        let a = boxed(&mut ed, 0.0, 0.0, 40.0, 40.0);
        let b = boxed(&mut ed, 100.0, 0.0, 40.0, 40.0);
        ed.selection = BTreeSet::from([a, b]);
        ed.group_selected();
        ed.selection.clear();
        ed.pointer_down(at(0.0, 20.0), NONE, 1);
        ed.pointer_up(at(0.0, 20.0), NONE);
        ed.delete_selected();
        assert!(ed.scene().is_empty());
    }

    #[test]
    fn a_marquee_takes_whole_groups() {
        let mut ed = Editor::default();
        let a = boxed(&mut ed, 0.0, 0.0, 40.0, 40.0);
        let b = boxed(&mut ed, 400.0, 0.0, 40.0, 40.0);
        ed.selection = BTreeSet::from([a, b]);
        ed.group_selected();
        ed.selection.clear();
        ed.pointer_down(at(-10.0, -10.0), NONE, 1);
        ed.pointer_move(at(60.0, 60.0), NONE);
        ed.pointer_up(at(60.0, 60.0), NONE);
        assert_eq!(ed.selection, BTreeSet::from([a, b]));
    }

    #[test]
    fn every_stencil_inserts_one_selected_group() {
        for (stencil, parts) in [
            (Stencil::Start, 1),
            (Stencil::Step, 1),
            (Stencil::Decision, 1),
            (Stencil::Class, 6),
            (Stencil::Actor, 6),
        ] {
            let mut ed = Editor::default();
            ed.insert_stencil(stencil, at(500.0, 400.0));
            assert_eq!(ed.scene().elements.len(), parts, "{stencil:?}");
            assert_eq!(ed.selection.len(), parts);
            let groups: BTreeSet<Option<Id>> =
                ed.scene().elements.iter().map(|e| e.group).collect();
            assert_eq!(groups.len(), 1);
            if parts > 1 {
                assert!(groups.iter().all(Option::is_some));
            }
            let b = ed.selection_bounds().expect("bounds");
            assert!(
                (b.center().x - 500.0).abs() < 60.0 && (b.center().y - 400.0).abs() < 70.0,
                "{stencil:?} is placed around the point: {b:?}"
            );
            // One undo takes the whole stencil away.
            ed.undo();
            assert!(ed.scene().is_empty());
        }
    }

    #[test]
    fn a_stencil_decision_joins_up_with_arrows() {
        let mut ed = Editor::default();
        ed.insert_stencil(Stencil::Step, at(100.0, 100.0));
        ed.insert_stencil(Stencil::Decision, at(400.0, 100.0));
        ed.set_tool(Tool::Arrow);
        drag(&mut ed, at(100.0, 100.0), at(400.0, 100.0), NONE);
        let arrow = ed.scene().elements.last().expect("arrow");
        assert!(arrow.from.is_some() && arrow.to.is_some());
    }
}
