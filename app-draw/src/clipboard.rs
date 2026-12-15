//! Drawings on the system clipboard as text: `ksic-draw:{json array of elements}`.

use std::collections::BTreeSet;

use crate::model::{Element, Id, Scene};

pub const PREFIX: &str = "ksic-draw:";

/// The selected elements as clipboard text, or `None` when nothing is selected.
pub fn encode(scene: &Scene, ids: &BTreeSet<Id>) -> Option<String> {
    let elements: Vec<&Element> = scene
        .elements
        .iter()
        .filter(|e| ids.contains(&e.id))
        .map(|e| &**e)
        .collect();
    if elements.is_empty() {
        return None;
    }
    let json = serde_json::to_string(&elements).ok()?;
    Some(format!("{PREFIX}{json}"))
}

/// Parse clipboard text written by [`encode`]; damaged elements are dropped.
pub fn decode(text: &str) -> Option<Vec<Element>> {
    let json = text.strip_prefix(PREFIX)?;
    let raw: Vec<Element> = serde_json::from_str(json).ok()?;
    let out: Vec<Element> = raw.into_iter().filter_map(Element::sanitized).collect();
    (!out.is_empty()).then_some(out)
}
