//! The main tab strip's frame plan: the tabs it shows, the slots that collapse as
//! a tab leaves it, the slots that grow back as one rejoins it, and the fade of a
//! tab that opens in it.
//!
//! The plan is diffed against the one drawn last frame, so every change to the tab
//! list, the split pane or a split exit is picked up without a hook at the
//! mutation. Widths come from last frame's layout, so a collapsing slot starts at
//! the width its tab really had.

use std::collections::{HashMap, HashSet};

use web_time::Instant;

use super::motion::Tween;
use super::split::SplitExitAction;
use super::*;

/// One entry of the strip as drawn.
#[derive(Clone, Debug)]
pub(super) enum Slot {
    /// A tab in the strip. `index` is its place in `Shell::tabs`.
    Tab {
        key: String,
        index: usize,
        label: String,
        enter: Option<Enter>,
    },
    /// A tab that just left the strip: an inert slot that collapses in place.
    /// `width` is its natural width in rems.
    Ghost {
        label: String,
        width: f32,
        tween: Tween,
    },
}

/// How a tab that rejoins the strip, or opens in it, comes in.
#[derive(Clone, Copy, Debug)]
pub(super) struct Enter {
    /// The width it grows to, in rems, or `None` to fade in at its own width.
    pub(super) grow: Option<f32>,
    pub(super) tween: Tween,
}

/// A tab the strip shows this frame, before its slot is planned.
pub(super) struct Visible {
    pub(super) key: String,
    pub(super) index: usize,
    pub(super) label: String,
}

/// What the strip remembers between frames.
#[derive(Default)]
pub(super) struct StripMotion {
    /// The slots drawn last frame, in order. A tab slot's position is its child
    /// index in the kit `TabBar`, so its laid-out bounds are `tab_scroll`'s item.
    pub(super) plan: Vec<Slot>,
    /// Natural width of each open tab, in rems, so a tab that rejoins the strip
    /// can grow back to it.
    pub(super) widths: HashMap<String, f32>,
    /// False until the first frame, so the strip a session restores does not
    /// animate in.
    pub(super) primed: bool,
}

/// The strip plan for this frame, from last frame's plan and the tabs now shown.
///
/// With `animate` off (reduced motion, or the first frame) the plan is just the
/// tabs. A tab that takes a removed tab's index, such as a note opened in the
/// active tab, replaced it in place, so neither animates.
pub(super) fn next_plan(
    prev: &[Slot],
    visible: &[Visible],
    widths: &HashMap<String, f32>,
    animate: bool,
    now: Instant,
) -> Vec<Slot> {
    if !animate {
        return visible
            .iter()
            .map(|tab| Slot::Tab {
                key: tab.key.clone(),
                index: tab.index,
                label: tab.label.clone(),
                enter: None,
            })
            .collect();
    }
    let shown: HashSet<&str> = visible.iter().map(|tab| tab.key.as_str()).collect();
    let drawn: HashSet<&str> = prev
        .iter()
        .filter_map(|slot| match slot {
            Slot::Tab { key, .. } => Some(key.as_str()),
            Slot::Ghost { .. } => None,
        })
        .collect();
    let left: HashSet<usize> = prev
        .iter()
        .filter_map(|slot| match slot {
            Slot::Tab { key, index, .. } if !shown.contains(key.as_str()) => Some(*index),
            _ => None,
        })
        .collect();
    let arrived: HashSet<usize> = visible
        .iter()
        .filter(|tab| !drawn.contains(tab.key.as_str()))
        .map(|tab| tab.index)
        .collect();
    let replaced: HashSet<usize> = left.intersection(&arrived).copied().collect();

    // Collapsing slots, each held after the last tab still shown before it.
    let mut ghosts: Vec<(Option<&str>, Slot)> = Vec::new();
    let mut last: Option<&str> = None;
    for slot in prev {
        match slot {
            Slot::Tab {
                key, index, label, ..
            } => {
                if shown.contains(key.as_str()) {
                    last = Some(key.as_str());
                } else if !replaced.contains(index)
                    && let Some(&width) = widths.get(key)
                    && width > 0.
                {
                    let ghost = Slot::Ghost {
                        label: label.clone(),
                        width,
                        tween: Tween::From(now),
                    };
                    ghosts.push((last, ghost));
                }
            }
            Slot::Ghost {
                label,
                width,
                tween,
            } if tween.running(now) => {
                let ghost = Slot::Ghost {
                    label: label.clone(),
                    width: *width,
                    tween: *tween,
                };
                ghosts.push((last, ghost));
            }
            Slot::Ghost { .. } => {}
        }
    }

    let mut plan = Vec::with_capacity(visible.len() + ghosts.len());
    plan.extend(
        ghosts
            .iter()
            .filter(|(anchor, _)| anchor.is_none())
            .map(|(_, slot)| slot.clone()),
    );
    for tab in visible {
        let enter = if drawn.contains(tab.key.as_str()) {
            // A tab already in the strip keeps a figure that is still running.
            prev.iter()
                .find_map(|slot| match slot {
                    Slot::Tab { key, enter, .. } if *key == tab.key => Some(*enter),
                    _ => None,
                })
                .flatten()
                .filter(|enter| enter.tween.running(now))
        } else if replaced.contains(&tab.index) {
            None
        } else {
            Some(Enter {
                grow: widths.get(&tab.key).copied().filter(|width| *width > 0.),
                tween: Tween::From(now),
            })
        };
        plan.push(Slot::Tab {
            key: tab.key.clone(),
            index: tab.index,
            label: tab.label.clone(),
            enter,
        });
        plan.extend(
            ghosts
                .iter()
                .filter(|(anchor, _)| *anchor == Some(tab.key.as_str()))
                .map(|(_, slot)| slot.clone()),
        );
    }
    plan
}

impl Shell {
    /// Plan the strip for this frame and keep frames coming while a figure runs.
    ///
    /// Last frame's laid-out widths are read first, while they still describe the
    /// strip that was drawn. Called once per render, before the strip is built.
    pub(super) fn settle_strip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let rem = f32::from(window.rem_size()).max(1.);
        for (pos, slot) in self.strip_motion.plan.iter().enumerate() {
            let Slot::Tab { key, enter, .. } = slot else {
                continue;
            };
            // A tab mid-growth is laid out short of its natural width.
            if enter.is_some_and(|enter| enter.grow.is_some()) {
                continue;
            }
            if let Some(bounds) = self.tab_scroll.bounds_for_item(pos) {
                let width = f32::from(bounds.size.width) / rem;
                if width > 0. {
                    self.strip_motion.widths.insert(key.clone(), width);
                }
            }
        }

        let unsplitting = self
            .split_exit
            .is_some_and(|exit| exit.action == SplitExitAction::Unsplit);
        let paths: Vec<&str> = self.notes().map(|tab| tab.path.as_str()).collect();
        let labels = tab_labels(&paths);
        let show = self.layout.show_extensions;
        let mut visible = Vec::with_capacity(self.tabs.len());
        let mut keys = HashSet::new();
        let mut ordinal = 0;
        for (index, tab) in self.tabs.iter().enumerate() {
            let (key, label) = match tab {
                Tab::Note(note) => {
                    let label = display_name(&labels[ordinal], show).to_owned();
                    ordinal += 1;
                    (format!("note:{}", note.path), label)
                }
                _ => match self.view_tab_identity(tab) {
                    Some((label, key)) => (key, label),
                    None => continue,
                },
            };
            keys.insert(key.clone());
            // A split tab is off the strip, except while it moves back into it.
            if self.is_split_tab(index) && !unsplitting {
                continue;
            }
            visible.push(Visible { key, index, label });
        }

        let animate = self.strip_motion.primed && !cx.reduce_motion();
        let plan = next_plan(
            &self.strip_motion.plan,
            &visible,
            &self.strip_motion.widths,
            animate,
            now,
        );
        self.strip_motion.plan = plan;
        self.strip_motion.primed = true;
        // A closed tab's collapsing slot took its width already, so forget it now.
        self.strip_motion.widths.retain(|key, _| keys.contains(key));

        let strip_running = self.strip_motion.plan.iter().any(|slot| match slot {
            Slot::Ghost { tween, .. } => tween.running(now),
            Slot::Tab { enter, .. } => enter.is_some_and(|enter| enter.tween.running(now)),
        });
        let split_running = self.split_enter.is_some_and(|tween| tween.running(now))
            || self.split_exit.is_some_and(|exit| exit.tween.running(now));
        if !split_running {
            self.split_enter = None;
        }
        if strip_running || split_running {
            let view = cx.entity_id();
            self.strip_repaint.request(view, window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::motion::ENTER;

    fn visible(tabs: &[(&str, usize)]) -> Vec<Visible> {
        tabs.iter()
            .map(|(key, index)| Visible {
                key: key.to_string(),
                index: *index,
                label: key.to_string(),
            })
            .collect()
    }

    fn settled(tabs: &[Visible]) -> Vec<Slot> {
        tabs.iter()
            .map(|tab| Slot::Tab {
                key: tab.key.clone(),
                index: tab.index,
                label: tab.label.clone(),
                enter: None,
            })
            .collect()
    }

    fn widths(tabs: &[(&str, f32)]) -> HashMap<String, f32> {
        tabs.iter().map(|(key, w)| (key.to_string(), *w)).collect()
    }

    fn now() -> Instant {
        // The clock only has to be a fixed point the tests step from.
        #[allow(clippy::disallowed_methods)]
        Instant::now()
    }

    fn labels(plan: &[Slot]) -> Vec<&str> {
        plan.iter()
            .map(|slot| match slot {
                Slot::Tab { label, .. } | Slot::Ghost { label, .. } => label.as_str(),
            })
            .collect()
    }

    #[test]
    fn an_unchanged_strip_has_no_motion() {
        let tabs = visible(&[("a", 0), ("b", 1)]);
        let prev = settled(&tabs);
        let plan = next_plan(&prev, &tabs, &widths(&[("a", 4.), ("b", 4.)]), true, now());
        assert_eq!(labels(&plan), ["a", "b"]);
        assert!(
            plan.iter()
                .all(|slot| matches!(slot, Slot::Tab { enter: None, .. }))
        );
    }

    #[test]
    fn a_closed_tab_collapses_after_the_tab_before_it_and_then_goes() {
        let prev = settled(&visible(&[("a", 0), ("b", 1), ("c", 2)]));
        let after = visible(&[("a", 0), ("c", 1)]);
        let memory = widths(&[("a", 4.), ("b", 3.), ("c", 4.)]);
        let t0 = now();
        let plan = next_plan(&prev, &after, &memory, true, t0);
        assert_eq!(labels(&plan), ["a", "b", "c"]);
        assert!(matches!(
            &plan[1],
            Slot::Ghost { width, tween, .. } if *width == 3. && tween.running(t0)
        ));
        // Once the figure has passed, the next plan drops the slot.
        let later = next_plan(&plan, &after, &memory, true, t0 + ENTER);
        assert_eq!(labels(&later), ["a", "c"]);
    }

    #[test]
    fn a_tab_without_a_remembered_width_leaves_no_slot() {
        let prev = settled(&visible(&[("a", 0), ("b", 1)]));
        let plan = next_plan(&prev, &visible(&[("a", 0)]), &widths(&[]), true, now());
        assert_eq!(labels(&plan), ["a"]);
    }

    #[test]
    fn a_tab_rejoining_the_strip_grows_to_its_remembered_width() {
        let prev = settled(&visible(&[("a", 0), ("c", 1)]));
        let rejoined = visible(&[("a", 0), ("b", 1), ("c", 2)]);
        let plan = next_plan(&prev, &rejoined, &widths(&[("b", 5.)]), true, now());
        assert!(matches!(
            &plan[1],
            Slot::Tab { key, enter: Some(Enter { grow: Some(w), .. }), .. }
                if key == "b" && *w == 5.
        ));
    }

    #[test]
    fn a_new_tab_fades_in_at_its_own_width() {
        let prev = settled(&visible(&[("a", 0)]));
        let plan = next_plan(
            &prev,
            &visible(&[("a", 0), ("b", 1)]),
            &widths(&[("a", 4.)]),
            true,
            now(),
        );
        assert!(matches!(
            &plan[1],
            Slot::Tab { key, enter: Some(Enter { grow: None, .. }), .. } if key == "b"
        ));
    }

    #[test]
    fn a_tab_that_takes_a_removed_tabs_place_is_replaced_instantly() {
        let prev = settled(&visible(&[("a", 0)]));
        let plan = next_plan(
            &prev,
            &visible(&[("b", 0)]),
            &widths(&[("a", 4.)]),
            true,
            now(),
        );
        assert_eq!(labels(&plan), ["b"]);
        assert!(matches!(&plan[0], Slot::Tab { enter: None, .. }));
    }

    #[test]
    fn reduced_motion_and_the_first_frame_do_not_animate() {
        let prev = settled(&visible(&[("a", 0), ("b", 1)]));
        let plan = next_plan(
            &prev,
            &visible(&[("a", 0)]),
            &widths(&[("b", 4.)]),
            false,
            now(),
        );
        assert_eq!(labels(&plan), ["a"]);
    }

    #[test]
    fn the_figure_eases_from_nothing_to_done_in_one_enter() {
        let start = now();
        let figure = Tween::From(start);
        assert_eq!(figure.eased(start), 0.);
        assert!(figure.running(start + ENTER / 2));
        assert_eq!(figure.eased(start + ENTER), 1.);
        assert!(!figure.running(start + ENTER));
        assert_eq!(Tween::Settled.eased(start), 1.);
        assert!(!Tween::Settled.running(start));
    }
}
