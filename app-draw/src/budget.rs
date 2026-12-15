//! Which visible elements get a full outline in a frame; the rest become flat swatches.

use std::collections::BTreeSet;

use crate::model::{Elements, Id, Kind};

/// Marks, parallel to `visible`, the elements the painter should outline. At most
/// `budget` unselected non-text elements are chosen, largest on-screen first; selected
/// elements are always outlined. Text never consumes the budget (it is never a swatch).
pub fn select_outlined(
    elements: &Elements,
    visible: &[usize],
    zoom: f32,
    selected: &BTreeSet<Id>,
    budget: usize,
) -> Vec<bool> {
    let mut out = vec![false; visible.len()];
    let mut candidates: Vec<(usize, f32)> = Vec::new();
    for (pos, &i) in visible.iter().enumerate() {
        let e = &elements[i];
        if e.kind == Kind::Text {
            continue;
        }
        if selected.contains(&e.id) {
            out[pos] = true;
            continue;
        }
        let b = e.bounds();
        candidates.push((pos, b.w.max(b.h) * zoom));
    }
    if candidates.len() <= budget {
        for (pos, _) in candidates {
            out[pos] = true;
        }
    } else if budget > 0 {
        let cut = candidates.len() - budget;
        candidates.select_nth_unstable_by(cut, |a, b| {
            a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0))
        });
        for (pos, _) in &candidates[cut..] {
            out[*pos] = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Element, Scene};

    fn boxed(scene: &mut Scene, w: f32) -> Id {
        scene.add(Element {
            kind: Kind::Rect,
            w,
            h: w,
            ..Element::default()
        })
    }

    #[test]
    fn under_budget_everything_outlines_and_text_is_ignored() {
        let mut scene = Scene::new();
        let a = boxed(&mut scene, 10.0);
        let b = boxed(&mut scene, 20.0);
        let t = scene.add(Element {
            kind: Kind::Text,
            text: "hi".into(),
            ..Element::default()
        });
        let visible: Vec<usize> = (0..3).collect();
        let selected = BTreeSet::from([a, b, t]);
        assert_eq!(
            select_outlined(&scene.elements, &visible, 1.0, &selected, 2),
            vec![true, true, false]
        );
    }

    #[test]
    fn largest_outlines_and_selected_always_does() {
        let mut scene = Scene::new();
        let small = boxed(&mut scene, 10.0);
        boxed(&mut scene, 30.0);
        boxed(&mut scene, 20.0);
        let visible: Vec<usize> = (0..3).collect();
        // Budget 1: without selection the largest wins.
        assert_eq!(
            select_outlined(&scene.elements, &visible, 1.0, &BTreeSet::new(), 1),
            vec![false, true, false]
        );
        // The small selected one is outlined too, and does not count against the budget.
        let selected = BTreeSet::from([small]);
        assert_eq!(
            select_outlined(&scene.elements, &visible, 1.0, &selected, 1),
            vec![true, true, false]
        );
        // Zoom scales all extents together, so ordering is unchanged.
        assert_eq!(
            select_outlined(&scene.elements, &visible, 0.5, &selected, 1),
            vec![true, true, false]
        );
    }
}
