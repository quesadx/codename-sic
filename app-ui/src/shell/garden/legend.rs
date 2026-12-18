//! The Garden's Legend: a key that shows the marks instead of describing them.
//!
//! Every row paints its mark with the same pieces the world is made of
//! ([`marks`](super::marks)), graded by the same hour, so the key can never drift from
//! the picture. The card docks flush to the pane's top-right corner under one bar.

use super::marks::{Plants, Shadows, Soil, Stand, Wood};
use super::*;

/// The picture beside each row: a 3.5rem by 2.5rem box, on the 4px rhythm.
const PICTURE_W: f32 = scale::X12 + scale::X2;
const PICTURE_H: f32 = scale::X10;

/// What a row of the key pictures.
#[derive(Clone, Copy)]
pub(in crate::shell) enum Specimen {
    Plant,
    Flower,
    Leaf,
    Bloom,
    Gray,
    Roots,
    Bed,
    Tree,
    Pine,
}

impl Specimen {
    pub(in crate::shell) const ALL: [Self; 9] = [
        Self::Plant,
        Self::Flower,
        Self::Leaf,
        Self::Bloom,
        Self::Gray,
        Self::Roots,
        Self::Bed,
        Self::Tree,
        Self::Pine,
    ];

    pub(in crate::shell) fn id(self) -> &'static str {
        match self {
            Self::Plant => "garden-legend-plant",
            Self::Flower => "garden-legend-flower",
            Self::Leaf => "garden-legend-leaf",
            Self::Bloom => "garden-legend-bloom",
            Self::Gray => "garden-legend-gray",
            Self::Roots => "garden-legend-roots",
            Self::Bed => "garden-legend-bed",
            Self::Tree => "garden-legend-tree",
            Self::Pine => "garden-legend-pine",
        }
    }

    pub(in crate::shell) fn name(self) -> &'static str {
        match self {
            Self::Plant => "Plant",
            Self::Flower => "Flower",
            Self::Leaf => "Leaf",
            Self::Bloom => "Bloom",
            Self::Gray => "Gray",
            Self::Roots => "Roots",
            Self::Bed => "Bed",
            Self::Tree => "Tree",
            Self::Pine => "Pine",
        }
    }

    pub(in crate::shell) fn meaning(self) -> &'static str {
        match self {
            Self::Plant => "A note, taller if longer",
            Self::Flower => "Picked by the note's name",
            Self::Leaf => "A note that links here",
            Self::Bloom => "Three notes link here",
            Self::Gray => "Not edited in 30 days",
            Self::Roots => "Links of the pointed plant",
            Self::Bed => "A folder, named below",
            Self::Tree => "One for every three notes",
            Self::Pine => "A folder at rest 30 days",
        }
    }
}

/// Paint one picture into a box of `w` by `h` pixels whose corner is `p(0, 0)`.
fn paint_specimen(
    specimen: Specimen,
    (w, h): (f32, f32),
    rem: f32,
    colors: PlantColors,
    p: &impl Fn(f32, f32) -> Point<Pixels>,
    window: &mut Window,
) {
    let day = colors.day;
    // Where things stand: feet a little above the box's floor, so a pool fits under.
    let ground = h - rem * scale::X3;
    let mut shadows = Shadows::new();
    let mut plants = Plants::new();
    let stand = |x: f32, height: f32, kind: Kind, in_refs: usize, bucket: usize| Stand {
        x,
        base: ground,
        top: ground - height * rem,
        lean: rem * 0.08,
        seed: 3,
        kind,
        in_refs,
        bucket,
        selected: false,
        sway: 0.,
    };
    let put = |shadows: &mut Shadows, plants: &mut Plants, stand: Stand| {
        shadows.plant(&stand, rem, &day, p);
        plants.add(&stand, rem, p);
    };
    match specimen {
        Specimen::Plant => {
            // One kind, two lengths: the longer note stands taller.
            put(
                &mut shadows,
                &mut plants,
                stand(w * 0.34, 1.1, Kind::Rose, 0, 0),
            );
            put(
                &mut shadows,
                &mut plants,
                stand(w * 0.7, 1.7, Kind::Rose, 0, 0),
            );
        }
        Specimen::Flower => {
            for (kind, at) in Kind::ALL.into_iter().zip([0.2, 0.5, 0.8]) {
                put(&mut shadows, &mut plants, stand(w * at, 1.3, kind, 0, 0));
            }
        }
        Specimen::Leaf => put(
            &mut shadows,
            &mut plants,
            stand(w * 0.5, 1.7, Kind::Rose, 2, 0),
        ),
        Specimen::Bloom => put(
            &mut shadows,
            &mut plants,
            stand(w * 0.5, 1.5, Kind::Rose, 3, 0),
        ),
        // Seven steps of age is a month: the head and stem are the muted gray.
        Specimen::Gray => put(
            &mut shadows,
            &mut plants,
            stand(w * 0.5, 1.3, Kind::Rose, 0, 14),
        ),
        Specimen::Roots => {
            // The pointed plant: its tile outlined and its links running along the
            // plot's axes, in the accent.
            let (dx, dy) = (rem * scale::ISO_DX * 0.5, rem * scale::ISO_DY * 0.5);
            let (x, y) = (w * 0.5, ground - dy * 0.25);
            let mut roots = PathBuilder::stroke(px(scale::HAIRLINE_PX));
            for side in [-1., 1.] {
                roots.move_to(p(x, y));
                roots.line_to(p(x + side * dx * 1.1, y + dy * 1.1));
            }
            let mut tile = PathBuilder::stroke(px(scale::HAIRLINE_PX));
            tile.move_to(p(x, y - dy));
            for (cx, cy) in [(x + dx, y), (x, y + dy), (x - dx, y), (x, y - dy)] {
                tile.line_to(p(cx, cy));
            }
            let at = Stand {
                base: y,
                top: y - 1.3 * rem,
                ..stand(x, 1.3, Kind::Rose, 0, 0)
            };
            put(&mut shadows, &mut plants, at);
            shadows.paint(colors, window);
            for (path, color) in [(roots, colors.accent.opacity(0.45)), (tile, colors.accent)] {
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
            plants.paint(colors, false, window);
            return;
        }
        Specimen::Bed => {
            // A one-tile slab at half scale: the whole bed fits the box.
            let half = rem * 0.5;
            let dy = half * scale::ISO_DY;
            let plot = Plot {
                top_x: w * 0.5,
                top_y: h * 0.5 - dy - half * scale::X2 * 0.5,
                cell: (0, 0),
                cols: 1,
                rows: 1,
                count: 2,
                seed: 11,
            };
            let mut soil = Soil::new();
            soil.add(&plot, half, &day, &mut shadows, 0., p);
            soil.paint(colors, window);
            shadows.paint(colors, window);
            return;
        }
        Specimen::Tree | Specimen::Pine => {
            let tree = Tree {
                x: w * 0.5,
                y: ground,
                r: rem * 0.7,
                pine: matches!(specimen, Specimen::Pine),
            };
            let mut wood = Wood::new();
            wood.add(&tree, 5, rem, &day, 0., p);
            wood.paint(colors, window);
            return;
        }
    }
    shadows.paint(colors, window);
    plants.paint(colors, false, window);
}

/// A picture of a mark, in a canvas of its own.
fn picture(specimen: Specimen, rem: f32, colors: PlantColors) -> impl IntoElement {
    let size = (rem * PICTURE_W, rem * PICTURE_H);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let origin = bounds.origin;
            let p = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));
            paint_specimen(specimen, size, rem, colors, &p, window);
        },
    )
    .flex_none()
    .w(px(size.0))
    .h(px(size.1))
}

impl Shell {
    /// What the marks mean, docked flush in the pane's top-right corner. The bar is the
    /// same folded or open, so nothing jumps when the key opens: `Arrange` and a
    /// `Legend` toggle cut by the app's hairline.
    pub(super) fn garden_legend(
        &self,
        hidden: bool,
        arranging: bool,
        colors: PlantColors,
        rem: f32,
        wind: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (foreground, muted) = (theme.foreground, theme.muted_foreground);
        let arrange = Button::new("garden-arrange")
            .label(if arranging { "Done" } else { "Arrange" })
            .xsmall()
            .ghost()
            .selected(arranging)
            .tooltip(
                if arranging {
                    "Leave arrange mode"
                } else {
                    "Move the beds on the grid (M)"
                }
                .to_owned(),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.garden_toggle_arrange(cx);
            }));
        let toggle = Button::new("garden-legend-toggle")
            .label("Legend")
            .xsmall()
            .ghost()
            .selected(!hidden)
            .tooltip(if hidden { "Show legend" } else { "Hide legend" }.to_owned())
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if let Some(view) = this.garden_view_mut() {
                    view.legend_hidden = !view.legend_hidden;
                }
                cx.notify();
            }));
        let cell = |button: Button| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .px(px(rem * scale::X2))
                .child(button)
        };
        let bar = div()
            .flex()
            .items_stretch()
            .h(px(rem * scale::BAR))
            .child(cell(arrange))
            .child(divider(cx))
            .child(cell(toggle));
        let card = div()
            .id("garden-legend")
            .test_support()
            .absolute()
            .right_0()
            .top_0()
            .flex()
            .flex_col()
            .max_h_full()
            .bg(theme.popover)
            .border_l_1()
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(muted)
            // Presses on the card are not drags or clicks on the world under it.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        if hidden {
            return card.child(bar).into_any_element();
        }
        let rows = Specimen::ALL.map(|specimen| {
            let label = format!("{} - {}", specimen.name(), specimen.meaning());
            div()
                .id(specimen.id())
                .role(gpui_kit::Role::ListItem)
                .test_support()
                .aria_label(label)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(rem * scale::X3))
                .h(px(rem * PICTURE_H))
                .child(picture(specimen, rem, colors))
                .child(
                    div()
                        .min_w_0()
                        .child(div().text_color(foreground).child(specimen.name()))
                        .child(div().truncate().child(specimen.meaning())),
                )
        });
        card.w(px(rem * scale::GARDEN_LEGEND))
            .child(bar.border_b_1().border_color(theme.border))
            .child(
                div()
                    .id("garden-legend-rows")
                    .role(gpui_kit::Role::List)
                    .aria_label("Legend")
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(rem * scale::X3))
                    // The first picture's flower head rises above its row, so the list
                    // starts a step lower than it ends.
                    .pt(px(rem * scale::X4))
                    .pb(px(rem * scale::X2))
                    .children(rows),
            )
            // The wind is the day's weather, not a mark: one quiet line under the rows,
            // so a still garden says why it is still.
            .child(
                div()
                    .id("garden-legend-wind")
                    .role(gpui_kit::Role::Status)
                    .test_support()
                    .aria_label(format!("Wind - {wind}"))
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(px(rem * scale::ROW))
                    .px(px(rem * scale::X3))
                    .border_t_1()
                    .border_color(theme.border)
                    .child(format!("Wind - {wind}")),
            )
            .into_any_element()
    }
}
