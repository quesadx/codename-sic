//! Measurement, not a gate: how long opening a Markdown note takes.
//! `cargo test --release -p app-ui --lib open_note_cost -- --ignored --nocapture`

use super::*;
use std::time::Instant;

/// Mixed Markdown (headings, prose, lists, a fence, links, emphasis) of about `bytes`.
fn markdown(bytes: usize) -> String {
    // `KSIC_BENCH_UNIQUE=1`: every block differs (a counter in each line), like a real note;
    // the default repeats one block, so the editor's per-line caches see few distinct lines.
    if std::env::var_os("KSIC_BENCH_UNIQUE").is_some() {
        let mut out = String::with_capacity(bytes + 256);
        let mut n = 0;
        while out.len() < bytes {
            out.push_str(&format!(
                "## Section {n}\n\nSome **bold** and *italic* prose with a [[link {n}]] and `code {n}`, \
                 enough words to wrap across a line or two of the editor.\n\n\
                 - one {n}\n- [ ] two {n}\n- three {n}\n\n```rust\nfn main_{n}() {{}}\n```\n\n"
            ));
            n += 1;
        }
        out.truncate(bytes);
        return out;
    }
    let block = "## Section\n\nSome **bold** and *italic* prose with a [[link]] and `code`, \
                 enough words to wrap across a line or two of the editor.\n\n\
                 - one\n- [ ] two\n- three\n\n```rust\nfn main() {}\n```\n\n";
    block.repeat(bytes / block.len() + 1)[..bytes].to_owned()
}

#[gpui_kit::test]
#[ignore = "measurement"]
fn open_note_cost(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    // `KSIC_BENCH_SIZES=1000000,2000` narrows the run, `KSIC_BENCH_RUNS=2` shortens it.
    let sizes: Vec<usize> = std::env::var("KSIC_BENCH_SIZES")
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_else(|_| vec![2_000, 20_000, 200_000, 1_000_000]);
    let runs: usize = std::env::var("KSIC_BENCH_RUNS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(5);
    for &size in &sizes {
        write(&temp.path().join(format!("n{size}.md")), &markdown(size));
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    for &size in &sizes {
        let mut load = Vec::new();
        let mut first = Vec::new();
        let mut steady = Vec::new();
        for _ in 0..runs {
            let path = format!("n{size}.md");
            let t = Instant::now();
            cx.update_window(handle, |_, window, cx| {
                shell.update(cx, |shell, cx| {
                    shell.open_note(path.clone(), OpenMode::NewTab, window, cx);
                });
            })
            .expect("open");
            cx.run_until_parked();
            load.push(t.elapsed());
            cx.update_window(handle, |_, window, cx| {
                let t = Instant::now();
                window.render_frame(cx);
                first.push(t.elapsed());
                window.render_frame(cx);
                let t = Instant::now();
                for _ in 0..5 {
                    window.render_frame(cx);
                }
                steady.push(t.elapsed() / 5);
                shell.update(cx, |shell, cx| {
                    if let Some(index) = shell.tab_index(&path) {
                        shell.remove_tab(index, window, cx);
                    }
                });
            })
            .expect("measure");
            cx.run_until_parked();
        }
        let median = |mut v: Vec<std::time::Duration>| {
            v.sort();
            v[v.len() / 2]
        };
        println!(
            "{size:>8} B: load+editor {:?}  first frame {:?}  steady frame {:?}",
            median(load),
            median(first),
            median(steady)
        );
    }
}

/// Private resident memory of this process in KiB.
fn rss_anon_kib() -> usize {
    app_core::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("RssAnon:"))
                .and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())
        })
        .unwrap_or(0)
}

/// Memory held by one open note. Linux only; run with `MALLOC_ARENA_MAX=1` for stable numbers:
/// `cargo test --release -p app-ui --lib open_note_memory -- --ignored --nocapture`
#[gpui_kit::test]
#[ignore = "measurement"]
fn open_note_memory(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let sizes: Vec<usize> = std::env::var("KSIC_BENCH_SIZES")
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_else(|_| vec![20_000, 200_000, 1_000_000]);
    for &size in &sizes {
        write(&temp.path().join(format!("n{size}.md")), &markdown(size));
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    for &size in &sizes {
        let path = format!("n{size}.md");
        let before = rss_anon_kib();
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_note(path.clone(), OpenMode::NewTab, window, cx);
            });
        })
        .expect("open");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            for _ in 0..4 {
                window.render_frame(cx);
            }
        })
        .expect("frames");
        let open = rss_anon_kib();
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                if let Some(index) = shell.tab_index(&path) {
                    shell.remove_tab(index, window, cx);
                }
            });
        })
        .expect("close");
        cx.run_until_parked();
        // GPUI keeps the last two frames' text layouts; frames after the close let them go.
        cx.update_window(handle, |_, window, cx| {
            for _ in 0..3 {
                window.render_frame(cx);
            }
        })
        .expect("frames after close");
        println!(
            "{size:>8} B: open +{} KiB ({:.1} B per byte), after close +{} KiB",
            open.saturating_sub(before),
            open.saturating_sub(before) as f64 * 1024.0 / size as f64,
            rss_anon_kib().saturating_sub(before)
        );
    }
}

/// Cost of the frame after one typed character in the middle of a note, by note size.
/// `cargo test --release -p app-ui --lib typing_frame_cost -- --ignored --nocapture`
#[gpui_kit::test]
#[ignore = "measurement"]
fn typing_frame_cost(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    let sizes: Vec<usize> = std::env::var("KSIC_BENCH_SIZES")
        .map(|v| v.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_else(|_| vec![2_000, 20_000, 200_000, 1_000_000]);
    for &size in &sizes {
        write(&temp.path().join(format!("n{size}.md")), &markdown(size));
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    for &size in &sizes {
        let path = format!("n{size}.md");
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_note(path.clone(), OpenMode::NewTab, window, cx);
            });
        })
        .expect("open");
        cx.run_until_parked();
        let editor = cx.update(|cx| active_editor(shell.read(cx)));
        let mut times = Vec::new();
        cx.update_window(handle, |_, window, cx| {
            for _ in 0..3 {
                window.render_frame(cx);
            }
            for _ in 0..11 {
                // The whole keystroke: the edit and the events it sets off (word count,
                // dirty flag), then the frame. One character in the middle of the note, at
                // a line end so the edit stays in prose.
                let t = Instant::now();
                editor.update(cx, |state, cx| {
                    let mut at = state.text().len() / 2;
                    while !state.text().is_char_boundary(at) || state.text().as_bytes()[at] != b'\n'
                    {
                        at += 1;
                    }
                    state.replace_range(at..at, "x", cx);
                });
                window.render_frame(cx);
                times.push(t.elapsed());
            }
        })
        .expect("type");
        times.remove(0);
        times.sort();
        println!(
            "{size:>8} B: keystroke (edit + frame) {:?}",
            times[times.len() / 2]
        );
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                if let Some(index) = shell.tab_index(&path) {
                    shell.remove_tab(index, window, cx);
                }
            });
        })
        .expect("close");
        cx.run_until_parked();
    }
}
