//! Uniform grid over the scene's painted bounds so hit-testing, culling, marquee
//! selection and snapping do not scan every element.
//!
//! Rebuilt lazily after any mutation (a `DerefMut` on `Elements` sets the dirty flag).
// shortcut: full rebuild on edit, upgrade to incremental updates if dragging on
// `huge100k` needs it.
use std::collections::HashMap;
use std::sync::Arc;

use crate::geom::Rect;
use crate::model::Element;

const CELL: f32 = 512.0;
/// Elements spanning more than this many cells on either axis live in `large`.
const SPAN: i32 = 4;

#[derive(Debug, Default)]
pub(crate) struct Index {
    cells: HashMap<(i32, i32), Vec<usize>>,
    large: Vec<usize>,
    bounds: Vec<Rect>,
}

fn cell_range(rect: &Rect) -> (i32, i32, i32, i32) {
    let x0 = (rect.x.min(rect.right()) / CELL).floor() as i32;
    let x1 = (rect.x.max(rect.right()) / CELL).floor() as i32;
    let y0 = (rect.y.min(rect.bottom()) / CELL).floor() as i32;
    let y1 = (rect.y.max(rect.bottom()) / CELL).floor() as i32;
    (x0, x1, y0, y1)
}

impl Index {
    pub(crate) fn build(elements: &[Arc<Element>]) -> Self {
        let mut index = Self {
            cells: HashMap::new(),
            large: Vec::new(),
            bounds: Vec::with_capacity(elements.len()),
        };
        for (i, e) in elements.iter().enumerate() {
            let b = e.painted_bounds();
            index.bounds.push(b);
            let (x0, x1, y0, y1) = cell_range(&b);
            if x1 - x0 > SPAN || y1 - y0 > SPAN {
                index.large.push(i);
                continue;
            }
            for x in x0..=x1 {
                for y in y0..=y1 {
                    index.cells.entry((x, y)).or_default().push(i);
                }
            }
        }
        index
    }

    /// Indices whose painted bounds intersect `rect`, in z-order.
    pub(crate) fn query(&self, rect: &Rect) -> Vec<usize> {
        let (x0, x1, y0, y1) = cell_range(rect);
        let w = i64::from(x1) - i64::from(x0) + 1;
        let h = i64::from(y1) - i64::from(y0) + 1;
        let mut out = Vec::new();
        // A query covering many cells scans the already z-ordered bounds list instead
        // of collecting and sorting candidates.
        let linear_limit = (self.bounds.len() / 8).max(1) as i64;
        if w <= 0 || h <= 0 || w.saturating_mul(h) > linear_limit {
            out.extend(
                self.bounds
                    .iter()
                    .enumerate()
                    .filter(|(_, b)| b.intersects(rect))
                    .map(|(i, _)| i),
            );
        } else {
            for x in x0..=x1 {
                for y in y0..=y1 {
                    if let Some(list) = self.cells.get(&(x, y)) {
                        out.extend(
                            list.iter()
                                .copied()
                                .filter(|&i| self.bounds[i].intersects(rect)),
                        );
                    }
                }
            }
            for &i in &self.large {
                if self.bounds[i].intersects(rect) {
                    out.push(i);
                }
            }
            out.sort_unstable();
            out.dedup();
        }
        out
    }
}
