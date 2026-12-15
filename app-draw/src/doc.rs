//! A scene with undo. History keeps `Arc` pointers, not copies, so a step costs one
//! pointer per element however large the drawing is.

use std::sync::Arc;

use crate::model::{Element, Elements, Scene};

/// How many steps undo remembers.
const UNDO_LIMIT: usize = 100;

type Snapshot = Vec<Arc<Element>>;

#[derive(Debug, Default)]
pub struct Doc {
    pub scene: Scene,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// The elements as they were when the current gesture began.
    pending: Option<Snapshot>,
    /// Counts committed changes; the UI saves when it differs from the saved one.
    pub rev: u64,
}

fn same(a: &Snapshot, b: &Snapshot) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| Arc::ptr_eq(x, y) || **x == **y)
}

impl Doc {
    pub fn new(scene: Scene) -> Self {
        Self {
            scene,
            ..Self::default()
        }
    }

    /// Start a gesture. Calling it again before `commit` keeps the first checkpoint.
    pub fn begin(&mut self) {
        if self.pending.is_none() {
            self.pending = Some(self.scene.elements.to_vec());
        }
    }

    pub fn is_open(&self) -> bool {
        self.pending.is_some()
    }

    /// End a gesture: one undo step when something changed, nothing otherwise.
    pub fn commit(&mut self) {
        let Some(before) = self.pending.take() else {
            return;
        };
        if same(&before, &self.scene.elements) {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.rev += 1;
    }

    /// Abandon a gesture and put the scene back as it was.
    pub fn cancel(&mut self) {
        if let Some(before) = self.pending.take() {
            self.scene.elements = Elements::from(before);
        }
    }

    /// Run one whole change as a single undo step.
    pub fn edit(&mut self, change: impl FnOnce(&mut Scene)) {
        self.begin();
        change(&mut self.scene);
        self.commit();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) -> bool {
        self.cancel();
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.scene.elements, Elements::from(previous)).to_vec();
        self.redo.push(now);
        self.rev += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        self.cancel();
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut self.scene.elements, Elements::from(next)).to_vec();
        self.undo.push(now);
        self.rev += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Element, Kind};

    fn rect() -> Element {
        Element {
            kind: Kind::Rect,
            w: 10.0,
            h: 10.0,
            ..Element::default()
        }
    }

    #[test]
    fn undo_and_redo_walk_the_steps() {
        let mut doc = Doc::default();
        doc.edit(|s| {
            s.add(rect());
        });
        doc.edit(|s| {
            s.add(rect());
        });
        assert_eq!(doc.scene.elements.len(), 2);
        assert!(doc.undo());
        assert_eq!(doc.scene.elements.len(), 1);
        assert!(doc.redo());
        assert_eq!(doc.scene.elements.len(), 2);
        assert!(!doc.redo());
    }

    #[test]
    fn an_unchanged_gesture_is_not_a_step() {
        let mut doc = Doc::default();
        doc.begin();
        doc.commit();
        assert!(!doc.can_undo());
        assert_eq!(doc.rev, 0);
    }

    #[test]
    fn a_new_change_clears_redo() {
        let mut doc = Doc::default();
        doc.edit(|s| {
            s.add(rect());
        });
        doc.undo();
        doc.edit(|s| {
            s.add(rect());
        });
        assert!(!doc.can_redo());
    }

    #[test]
    fn cancel_restores() {
        let mut doc = Doc::default();
        doc.begin();
        doc.scene.add(rect());
        doc.cancel();
        assert!(doc.scene.is_empty());
    }

    #[test]
    fn history_is_capped() {
        let mut doc = Doc::default();
        for _ in 0..UNDO_LIMIT + 20 {
            doc.edit(|s| {
                s.add(rect());
            });
        }
        let mut steps = 0;
        while doc.undo() {
            steps += 1;
        }
        assert_eq!(steps, UNDO_LIMIT);
    }
}
