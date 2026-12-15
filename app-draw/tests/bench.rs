//! Heavy-board fixtures and timings (native only). Ignored by default:
//! `cargo test --release -p app-draw --test bench -- --ignored --nocapture`.

#![allow(clippy::disallowed_methods)]

use std::collections::BTreeSet;
use std::time::Instant;

use app_draw::{Editor, Element, Kind, Mods, Pt, Rect, Scene, from_svg, to_svg};

/// Deterministic grid of every element kind; fit-to-window shows all of it.
pub fn make_scene(n: usize) -> Scene {
    let cols = (n as f64).sqrt().ceil() as usize;
    let mut scene = Scene::new();
    let mut boxes: Vec<u32> = Vec::new();
    let cell_w = 180.0;
    let cell_h = 130.0;
    for i in 0..n {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        let x = col * cell_w + 10.0;
        let y = row * cell_h + 10.0;
        let color = (i % 6) as u8;
        let size = (i % 3) as u8;
        let mut e = match i % 10 {
            0 | 7 | 8 => Element {
                kind: if i % 10 == 7 {
                    Kind::Diamond
                } else {
                    Kind::Rect
                },
                x,
                y,
                w: 100.0,
                h: 60.0,
                color,
                size,
                fill: i % 2 == 0,
                round: i % 10 == 8,
                ..Element::default()
            },
            1 => Element {
                kind: Kind::Ellipse,
                x,
                y,
                w: 100.0,
                h: 60.0,
                color,
                size,
                fill: false,
                ..Element::default()
            },
            2 => {
                let pts = (0..40)
                    .map(|k| {
                        let t = k as f32 / 39.0;
                        Pt::new(x + t * 100.0, y + 30.0 + (t * 9.0).sin() * 20.0)
                    })
                    .collect();
                Element {
                    kind: Kind::Path,
                    pts,
                    color,
                    size,
                    ..Element::default()
                }
            }
            3 => Element {
                kind: Kind::Rect,
                x,
                y,
                w: 110.0,
                h: 60.0,
                text: format!("Box {i}"),
                color,
                size,
                fill: true,
                ..Element::default()
            },
            4 => Element {
                kind: Kind::Text,
                x: x + 5.0,
                y: y + 20.0,
                text: format!("Text {i}"),
                color,
                size,
                ..Element::default()
            },
            5 | 9 => Element {
                kind: Kind::Arrow,
                pts: vec![Pt::new(x, y + 30.0), Pt::new(x + 100.0, y + 30.0)],
                color,
                size,
                ..Element::default()
            },
            _ => {
                let (from, to) = (boxes.last().copied(), boxes.iter().rev().nth(1).copied());
                Element {
                    kind: Kind::Arrow,
                    pts: vec![Pt::new(x, y + 10.0), Pt::new(x + 90.0, y + 50.0)],
                    color,
                    size,
                    from,
                    to,
                    ..Element::default()
                }
            }
        };
        if e.kind == Kind::Text {
            e.x = x;
        }
        let is_box = e.is_boxy();
        let id = scene.add(e);
        if is_box {
            boxes.push(id);
        }
    }
    scene
}

fn fixture(n: usize, name: &str) -> Scene {
    let scene = make_scene(n);
    let svg = to_svg(&scene);
    if let Ok(dir) = std::env::var("DUMP_DIR") {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(format!("{dir}/{name}"), &svg);
    }
    scene
}

#[test]
#[ignore]
fn write_fixtures() {
    let a = fixture(20_000, "big20k.svg");
    let b = fixture(100_000, "huge100k.svg");
    eprintln!(
        "big20k: {} elements, {} bytes",
        a.elements.len(),
        to_svg(&a).len()
    );
    eprintln!(
        "huge100k: {} elements, {} bytes",
        b.elements.len(),
        to_svg(&b).len()
    );
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

#[test]
#[ignore]
fn timing() {
    for (name, n) in [("big20k", 20_000), ("huge100k", 100_000)] {
        let scene = fixture(n, "unused");
        let t = Instant::now();
        let svg = to_svg(&scene);
        let to_svg_ms = ms(t);
        let t = Instant::now();
        let parsed = from_svg(&svg).expect("reads");
        let from_svg_ms = ms(t);
        assert_eq!(parsed.scene.elements.len(), scene.elements.len());

        // 1,000 hit tests at deterministic pseudo-random points across the page.
        let mut seed: u64 = 0x9e3779b97f4a7c15;
        let mut pts = Vec::with_capacity(1000);
        for _ in 0..1000 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let x = ((seed >> 33) % 20_000) as f32;
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let y = ((seed >> 33) % 20_000) as f32;
            pts.push(Pt::new(x, y));
        }
        let t = Instant::now();
        let mut hits = 0;
        for p in &pts {
            if scene.hit(*p, 4.0).is_some() {
                hits += 1;
            }
        }
        let hit_ms = ms(t);

        // Snap lines for a drag: all elements except two.
        let mut ed = Editor::new(scene.clone());
        let exclude: BTreeSet<u32> = BTreeSet::from([1, 2]);
        let t = Instant::now();
        let near = Rect::new(0.0, 0.0, 1024.0, 1024.0);
        let (xs, ys) = ed.snap_lines(&exclude, near);
        let snap_ms = ms(t);

        // Select-all drag: pointer down inside an element and move it.
        ed.key(
            "a",
            Mods {
                ctrl: true,
                shift: false,
                alt: false,
            },
        );
        let first = scene
            .elements
            .iter()
            .find(|e| e.kind == Kind::Rect)
            .expect("rect");
        let b = first.bounds();
        let c = b.center();
        let screen = ed.view.to_screen(c);
        let t = Instant::now();
        ed.pointer_down(screen, Mods::default(), 1);
        let down_ms = ms(t);
        let t = Instant::now();
        for k in 1..=10 {
            ed.pointer_move(
                Pt::new(screen.x + k as f32 * 2.0, screen.y + k as f32),
                Mods::default(),
            );
        }
        let drag_ms = ms(t) / 10.0;
        let _ = (hits, xs.len(), ys.len());
        eprintln!(
            "{name}: to_svg {to_svg_ms:.1} ms, from_svg {from_svg_ms:.1} ms, \
             1000 hits {hit_ms:.2} ms ({hits} hits), snap_lines {snap_ms:.2} ms \
             ({} x {} y), select-all down {down_ms:.2} ms, \
             pointer move {drag_ms:.2} ms",
            xs.len(),
            ys.len(),
        );
    }
}
