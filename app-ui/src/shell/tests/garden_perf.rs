use super::*;
use std::time::Instant;

/// Measurement, not a gate: `cargo nextest run --release -p app-ui garden_frame --run-ignored all --no-capture`.
#[gpui_kit::test]
#[ignore = "measurement"]
fn garden_frame_cost(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let n = 5000;
    for i in 0..n {
        write(
            &temp.path().join(format!("f{}/n{i}.md", i % 100)),
            &format!(
                "# n{i}\n\n[[n{}]] [[n{}]]\n{}",
                (i * 7 + 1) % n,
                (i * 13 + 5) % n,
                "x".repeat(i % 3000)
            ),
        );
    }
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.show_garden(window, cx));
    })
    .expect("open");
    for _ in 0..20 {
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let frames = 60;
        let t = Instant::now();
        for _ in 0..frames {
            window.render_frame(cx);
        }
        println!("garden idle frame: {:?}", t.elapsed() / frames);
        let t = Instant::now();
        for k in 0..frames {
            let sign = if k % 2 == 0 { 1. } else { -1. };
            shell.update(cx, |shell, cx| {
                shell.garden_pan_by((sign * 40., sign * 15.), window, cx)
            });
            window.render_frame(cx);
        }
        println!("garden pan frame:  {:?}", t.elapsed() / frames);
        // The same still frame with a wind blowing: every stem, tree and tuft sways.
        let _gale = garden::TestWind::blow(0.6);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let t = Instant::now();
        for _ in 0..frames {
            window.render_frame(cx);
        }
        println!("garden windy frame: {:?}", t.elapsed() / frames);
        drop(_gale);
        shell.update(cx, |shell, cx| shell.show_home(window, cx));
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let t = Instant::now();
        for _ in 0..frames {
            window.render_frame(cx);
        }
        println!("home frame (shell baseline): {:?}", t.elapsed() / frames);
    })
    .expect("measure");
}

/// How long the Garden takes to appear, in the four ways a user meets it: the first open
/// (cold index), a return to its tab, the same after a note is saved elsewhere, and a
/// torn-off window. Each line is wall time with the background work run to completion
/// (the test scheduler runs it inline), so it is the sum a user waits, not a frame.
/// `cargo test -p app-ui --lib garden_open_cost -- --ignored --nocapture`.
#[gpui_kit::test]
#[ignore = "measurement"]
fn garden_open_cost(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("vault");
    let state = tempfile::tempdir().expect("state");
    let n = 5000;
    for i in 0..n {
        write(
            &temp.path().join(format!("f{}/n{i}.md", i % 100)),
            &format!(
                "# n{i}\n\n[[n{}]] [[n{}]]\n{}",
                (i * 7 + 1) % n,
                (i * 13 + 5) % n,
                "x".repeat(i % 3000)
            ),
        );
    }
    let index = state.path().join("index.db");
    let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
    cx.run_until_parked();
    let open = |cx: &mut TestAppContext, what: &str| {
        let t = Instant::now();
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.show_garden(window, cx));
        })
        .expect("open");
        cx.run_until_parked();
        let loaded = t.elapsed();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("frame");
        println!(
            "{what}: loaded {loaded:?}, first frame after {:?}",
            t.elapsed() - loaded
        );
    };
    open(cx, "first open (cold index)");
    for _ in 0..2 {
        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.show_home(window, cx));
        })
        .expect("home");
        cx.run_until_parked();
        open(cx, "return to the tab");
    }
    // A save elsewhere reloads a visible Garden; the same load path.
    let t = Instant::now();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.load_garden(window, cx));
    })
    .expect("reload");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("frame");
    println!("reload in place: {:?}", t.elapsed());

    let t = Instant::now();
    cx.update_window(handle, |_, window, cx| {
        let index = shell.read(cx).garden_index().expect("garden tab");
        shell.update(cx, |shell, cx| {
            shell.tear_off_tab_by_index(index, false, window, cx)
        });
    })
    .expect("tear off");
    cx.run_until_parked();
    let old = shell.entity_id();
    let (new_handle, new_shell) = cx.update(|cx| {
        Shell::live_windows(cx)
            .into_iter()
            .find(|(_, shell)| shell.entity_id() != old)
            .expect("torn-off shell")
    });
    let built = t.elapsed();
    cx.update_window(new_handle, |_, window, cx| window.render_frame(cx))
        .expect("new frame");
    let loaded = cx.update(|cx| {
        new_shell
            .read(cx)
            .garden_view()
            .is_some_and(|view| matches!(view.state, garden::GardenLoad::Loaded(_)))
    });
    println!(
        "tear-off: window built {built:?}, first frame after {:?}, garden loaded by then: {loaded}",
        t.elapsed() - built
    );
}
