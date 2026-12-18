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
        window.press("escape", cx);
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
