//! Ignored measurements for the PDF viewer and tab drag (M49-001):
//! `KSIC_BENCH_PDF=/path.pdf cargo test --release -p app-ui --lib perf_m49 -- --ignored --nocapture`

use super::*;
use gpui_kit::{
    InputEvent as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollDelta,
    ScrollEvent,
};
use std::time::Instant;

fn copy_bench_pdf(temp: &Path) -> bool {
    let Some(path) = std::env::var_os("KSIC_BENCH_PDF") else {
        return false;
    };
    fs::copy(PathBuf::from(path), temp.join("bench.pdf")).is_ok()
}

fn open_two_note_tabs(cx: &mut TestAppContext) -> (TempDir, AnyWindowHandle, Entity<Shell>) {
    let temp = fixture_vault();
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open zeta");
    cx.run_until_parked();
    (temp, handle, shell)
}

fn pump_pdf_page(handle: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    for _ in 0..80 {
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("frame");
        if cx.update(|cx| shell.read(cx).pdf.has_image("bench.pdf", 0)) {
            return;
        }
    }
}

#[gpui_kit::test]
#[ignore = "measurement"]
fn tab_drag_frame_cost(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_two_note_tabs(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let frames = 120u32;
        let t = Instant::now();
        for _ in 0..frames {
            window.render_frame(cx);
        }
        println!("idle note frame: {:?}", t.elapsed() / frames);

        let from = window
            .within("tab-strip")
            .find_by_label("zeta.md")
            .bounds()
            .center();
        let content = window.find("content-panes").bounds();
        let target = point(content.right() - px(24.), content.center().y);
        let mid = content.center();
        let modifiers = Modifiers::default();
        window.dispatch_event(
            MouseMoveEvent {
                position: from,
                pressed_button: None,
                modifiers,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: from,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        for step in 1..=8 {
            let f = step as f32 / 8.;
            let position = point(
                from.x + (target.x - from.x) * f,
                from.y + (target.y - from.y) * f,
            );
            window.dispatch_event(
                MouseMoveEvent {
                    position,
                    pressed_button: Some(MouseButton::Left),
                    modifiers,
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        }
        println!(
            "drag active: {}, target: {:?}",
            shell.read(cx).tab_drag.is_some(),
            shell.read(cx).tab_drop
        );
        let t = Instant::now();
        for k in 0..frames {
            let jitter = if k % 2 == 0 { 2. } else { 0. };
            let position = point(target.x - px(jitter), target.y + px(jitter));
            window.dispatch_event(
                MouseMoveEvent {
                    position,
                    pressed_button: Some(MouseButton::Left),
                    modifiers,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        }
        println!("drag move over target frame: {:?}", t.elapsed() / frames);

        window.dispatch_event(
            MouseMoveEvent {
                position: mid,
                pressed_button: Some(MouseButton::Left),
                modifiers,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        let t = Instant::now();
        for k in 0..frames {
            let jitter = if k % 2 == 0 { 1. } else { 0. };
            let position = point(mid.x + px(jitter), mid.y);
            window.dispatch_event(
                MouseMoveEvent {
                    position,
                    pressed_button: Some(MouseButton::Left),
                    modifiers,
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        }
        println!("drag move no target frame: {:?}", t.elapsed() / frames);
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: mid,
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("measure drag");
}

#[gpui_kit::test]
#[ignore = "measurement"]
fn pdf_frame_cost(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    if !copy_bench_pdf(temp.path()) {
        fs::write(temp.path().join("bench.pdf"), super::pdf::sample_pdf(3)).expect("PDF fixture");
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.update(cx, |shell, cx| shell.open_file("bench.pdf", window, cx)));
    })
    .expect("open PDF");
    pump_pdf_page(handle, &shell, cx);
    cx.update(|cx| {
        let shell = shell.read(cx);
        println!(
            "PDF pages: {}, cache bytes: {}",
            shell.pdf.page_count("bench.pdf").unwrap_or(0),
            shell.pdf.cache_bytes("bench.pdf")
        );
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let frames = 60u32;
        let t = Instant::now();
        for _ in 0..frames {
            window.render_frame(cx);
        }
        println!("PDF idle frame: {:?}", t.elapsed() / frames);

        let center = window.find("pdf-scroll").bounds().center();
        let modifiers = Modifiers::default();
        for _ in 0..3 {
            window.dispatch_event(
                ScrollEvent {
                    position: center,
                    delta: ScrollDelta::Pixels(point(px(0.), px(1.))),
                    modifiers,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        }
        let t = Instant::now();
        for _ in 0..frames {
            window.dispatch_event(
                ScrollEvent {
                    position: center,
                    delta: ScrollDelta::Pixels(point(px(0.), px(1.))),
                    modifiers,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        }
        println!("PDF scroll frame: {:?}", t.elapsed() / frames);

        let t = Instant::now();
        for k in 0..30 {
            let key = if k % 2 == 0 { "=" } else { "0" };
            shell.update(cx, |shell, cx| shell.pdf_key(key, window, cx));
            window.draw(cx).clear(cx);
        }
        println!("PDF zoom frame: {:?}", t.elapsed() / 30);
    })
    .expect("measure PDF frames");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.activate_tab(0, window, cx));
        window.render_frame(cx);
    })
    .expect("hide PDF");
    cx.update(|cx| {
        println!(
            "PDF cache bytes after hiding the tab: {}",
            shell.read(cx).pdf.cache_bytes("bench.pdf")
        );
    });
}

#[gpui_kit::test]
#[ignore = "measurement"]
fn pdf_tear_off_latency(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    if !copy_bench_pdf(temp.path()) {
        fs::write(temp.path().join("bench.pdf"), super::pdf::sample_pdf(3)).expect("PDF fixture");
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.update(cx, |shell, cx| shell.open_file("bench.pdf", window, cx)));
    })
    .expect("open PDF");
    pump_pdf_page(handle, &shell, cx);

    let start = Instant::now();
    let mut call_time = std::time::Duration::ZERO;
    cx.update_window(handle, |_, window, cx| {
        let index = shell.read(cx).tab_index_file("bench.pdf").expect("PDF tab");
        let t = Instant::now();
        shell.update(cx, |shell, cx| {
            shell.tear_off_tab_by_index(index, false, window, cx);
        });
        call_time = t.elapsed();
    })
    .expect("tear off PDF");
    cx.run_until_parked();
    let built = start.elapsed();
    let old_id = shell.entity_id();
    let (new_handle, new_shell) = cx.update(|cx| {
        Shell::live_windows(cx)
            .into_iter()
            .find(|(_, shell)| shell.entity_id() != old_id)
            .expect("torn-off shell")
    });
    cx.update(|cx| {
        let new = new_shell.read(cx);
        println!(
            "PDF tear-off call {:?}, window built in {:?}; parsed now: {}, page ready now: {}, cached bytes: {}",
            call_time,
            built,
            new.pdf.page_count("bench.pdf").is_some(),
            new.pdf.has_image("bench.pdf", 0),
            new.pdf.cache_bytes("bench.pdf")
        );
    });
    for _ in 0..80 {
        cx.run_until_parked();
        cx.update_window(new_handle, |_, window, cx| window.render_frame(cx))
            .expect("new frame");
        if cx.update(|cx| new_shell.read(cx).pdf.has_image("bench.pdf", 0)) {
            break;
        }
    }
    println!("PDF tear-off first page ready after {:?}", start.elapsed());
}

#[gpui_kit::test]
#[ignore = "measurement"]
fn workspace_drop_cost(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_two_note_tabs(cx);
    let workspace = Workspace {
        tabs: vec![TabEntry::note("alpha.md"), TabEntry::note("zeta.md")],
        active: Some(TabEntry::note("alpha.md")),
        split: None,
        collapsed: Default::default(),
    };
    let root = cx.update(|cx| {
        shell
            .read(cx)
            .vault
            .as_ref()
            .expect("vault")
            .vault
            .root()
            .to_path_buf()
    });
    let mut sync_times = Vec::new();
    for _ in 0..50 {
        let t = Instant::now();
        workspace.save(&root).expect("sync workspace save");
        sync_times.push(t.elapsed());
    }
    sync_times.sort();
    println!(
        "Workspace::save (old synchronous save_workspace path): p50 {:?}, p90 {:?}, max {:?}",
        sync_times[25], sync_times[45], sync_times[49]
    );

    let mut drop_times = Vec::new();
    for _ in 0..50 {
        cx.update_window(handle, |_, window, cx| {
            let t = Instant::now();
            shell.update(cx, |shell, cx| {
                shell.unsplit(window, cx);
            });
            drop_times.push(t.elapsed());
        })
        .expect("unsplit");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            let t = Instant::now();
            shell.update(cx, |shell, cx| {
                assert!(shell.split_tab(1, SplitSide::Right, window, cx));
            });
            drop_times.push(t.elapsed());
        })
        .expect("split");
        cx.run_until_parked();
    }
    drop_times.sort();
    println!(
        "split/unsplit drop call (async save): p50 {:?}, p90 {:?}, max {:?}",
        drop_times[50], drop_times[90], drop_times[99]
    );
}

#[gpui_kit::test]
#[ignore = "measurement"]
fn vault_listing_reuse_cost(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    for i in 0..2000 {
        write(&temp.path().join(format!("f{}/n{i}.md", i % 50)), "# n\n");
    }
    write(&temp.path().join("zeta.md"), "zeta");
    let (_handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    let mut walk_times = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        let opened = open_vault(temp.path()).expect("walk vault");
        std::hint::black_box(opened.notes.len());
        walk_times.push(t.elapsed());
    }
    walk_times.sort();
    let mut clone_times = Vec::new();
    let view = cx.update(|cx| shell.read(cx).vault.as_ref().expect("vault").clone());
    for _ in 0..20 {
        let t = Instant::now();
        let copy = view.clone();
        std::hint::black_box(copy.notes.len());
        clone_times.push(t.elapsed());
    }
    clone_times.sort();
    println!(
        "2,000-note vault listing: open_vault walk p50 {:?} p90 {:?}; VaultView clone p50 {:?} p90 {:?}",
        walk_times[10], walk_times[18], clone_times[10], clone_times[18]
    );
}

#[gpui_kit::test]
#[ignore = "measurement"]
fn tear_off_window_cost_large_vault(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    for i in 0..2000 {
        write(&temp.path().join(format!("f{}/n{i}.md", i % 50)), "# n\n");
    }
    write(&temp.path().join("zeta.md"), "zeta");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("zeta.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open zeta");
    cx.run_until_parked();
    let start = Instant::now();
    let mut call_time = std::time::Duration::ZERO;
    cx.update_window(handle, |_, window, cx| {
        let index = shell.read(cx).tab_index("zeta.md").expect("zeta");
        let t = Instant::now();
        shell.update(cx, |shell, cx| {
            shell.tear_off_tab_by_index(index, false, window, cx);
        });
        call_time = t.elapsed();
    })
    .expect("tear off note");
    cx.run_until_parked();
    let built = start.elapsed();
    let old_id = shell.entity_id();
    let (new_handle, new_shell) = cx.update(|cx| {
        Shell::live_windows(cx)
            .into_iter()
            .find(|(_, shell)| shell.entity_id() != old_id)
            .expect("torn-off shell")
    });
    cx.update_window(new_handle, |_, window, cx| window.render_frame(cx))
        .expect("new frame");
    let notes = cx.update(|cx| {
        new_shell
            .read(cx)
            .vault
            .as_ref()
            .map_or(0, |view| view.notes.len())
    });
    println!(
        "note tear-off on 2,000-note vault: call {:?}, window built {:?}, first frame {:?}, notes {}",
        call_time,
        built,
        start.elapsed(),
        notes
    );
}
