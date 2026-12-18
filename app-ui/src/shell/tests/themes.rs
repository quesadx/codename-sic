use super::*;
use crate::theme::scheme::{self, role};
use app_runtime::Theme as Choice;

fn named(id: &str) -> Choice {
    Choice::Named(id.to_owned())
}

/// A shell on a throwaway vault and config folder, with the app's theme applied.
fn themed_shell(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>, TempDir, TempDir) {
    let vault = note_fixture();
    let config = tempfile::tempdir().expect("config dir");
    // Opening a shell resets the kit, so the theme goes on after it.
    let (handle, shell) = open_shell_with_app_paths(vault.path(), config.path(), cx);
    cx.update(|cx| crate::theme::init(cx, &Choice::Dark, &[]));
    cx.run_until_parked();
    (handle, shell, vault, config)
}

fn row_index(shell: &Entity<Shell>, id: &str, cx: &mut TestAppContext) -> IndexPath {
    cx.update(|cx| {
        shell
            .read(cx)
            .palette
            .as_ref()
            .and_then(|palette| palette.themes.as_ref())
            .and_then(|picker| picker.index_of(&named(id)))
            .unwrap_or_else(|| panic!("{id} is in the picker"))
    })
}

fn background(cx: &mut TestAppContext) -> gpui_kit::Hsla {
    cx.update(|cx| cx.theme().colors.background)
}

fn saved_theme(config: &Path) -> Choice {
    app_runtime::Config::load(&AppPaths::from_dirs(
        config.to_path_buf(),
        config.join("data"),
        config.join("state"),
    ))
    .settings
    .theme
}

#[gpui_kit::test]
fn the_picker_previews_a_row_and_escape_puts_the_saved_theme_back(cx: &mut TestAppContext) {
    let (handle, shell, _vault, config) = themed_shell(cx);
    let dark = background(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.open_theme_picker(window, cx));
        window.render_frame(cx);
    })
    .expect("open the picker");

    let nord = row_index(&shell, "nord", cx);
    cx.update(|cx| {
        shell.update(cx, |shell, cx| shell.preview_theme(nord, cx));
        assert_eq!(crate::theme::active(cx), named("nord"));
        assert_ne!(cx.theme().colors.background, dark);
    });
    // The same row again does nothing, and a preview writes nothing.
    assert!(!config.path().join("settings.json").exists());

    let github = row_index(&shell, "github", cx);
    cx.update(|cx| {
        shell.update(cx, |shell, cx| shell.preview_theme(github, cx));
        assert!(!cx.theme().is_dark(), "a light scheme flips the mode");
    });

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.close_palette(window, cx));
    })
    .expect("escape");
    cx.update(|cx| {
        assert_eq!(crate::theme::active(cx), Choice::Dark);
        assert!(cx.theme().is_dark());
        assert_eq!(cx.theme().colors.background, dark);
    });
    assert!(!config.path().join("settings.json").exists());
}

#[gpui_kit::test]
fn the_highlight_starts_on_the_saved_theme_within_two_frames(cx: &mut TestAppContext) {
    let (handle, shell, _vault, _config) = themed_shell(cx);
    cx.update(|cx| crate::theme::apply(cx, &named("nord"), None));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.open_theme_picker(window, cx));
        // As the platform's frames go: the callback runs before the first draw (no rows
        // yet, so it tries again), then the draw builds the list, then it lands.
        // No timer is waited for, so no clock needs to move.
        window.simulate_next_frame(cx);
        window.render_frame(cx);
        window.simulate_next_frame(cx);
        window.render_frame(cx);
    })
    .expect("open the picker");
    let nord = row_index(&shell, "nord", cx);
    cx.update(|cx| {
        let state = shell
            .read(cx)
            .palette
            .as_ref()
            .expect("palette")
            .state
            .clone();
        assert_eq!(state.read(cx).selected_index(), Some(nord));
        // Landing on the saved row is not a preview of it.
        assert_eq!(crate::theme::active(cx), named("nord"));
    });
}

#[gpui_kit::test]
fn enter_keeps_the_theme_and_saves_it_for_the_next_launch(cx: &mut TestAppContext) {
    let (handle, shell, _vault, config) = themed_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.open_theme_picker(window, cx));
        window.render_frame(cx);
    })
    .expect("open the picker");
    let at = row_index(&shell, "gruvbox-dark-hard", cx);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.preview_theme(at, cx);
            shell.confirm_theme(at, window, cx);
        });
        window.render_frame(cx);
        assert!(window.try_find("palette").is_none());
    })
    .expect("confirm");
    cx.update(|cx| assert_eq!(crate::theme::active(cx), named("gruvbox-dark-hard")));
    assert_eq!(saved_theme(config.path()), named("gruvbox-dark-hard"));

    // A fresh start reads it back: the saved id resolves to the same colours.
    cx.update(|cx| {
        let expected = scheme::find_bundled("gruvbox-dark-hard").expect("bundled");
        let applied = crate::theme::apply(cx, &saved_theme(config.path()), None);
        assert_eq!(applied, named("gruvbox-dark-hard"));
        let bg = expected.colors[role::BACKGROUND];
        assert_eq!(
            cx.theme().colors.background,
            gpui_kit::rgb((u32::from(bg[0]) << 16) | (u32::from(bg[1]) << 8) | u32::from(bg[2]))
                .into()
        );
    });
}

#[gpui_kit::test]
fn an_unknown_theme_name_falls_back_to_dark(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let applied = crate::theme::apply(cx, &named("no-such-theme"), None);
        assert_eq!(applied, Choice::Dark);
        assert_eq!(crate::theme::active(cx), Choice::Dark);
        assert!(cx.theme().is_dark());
    });
}

#[gpui_kit::test]
fn every_scheme_paints_without_a_stock_colour_left_over(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::init(cx, &Choice::Dark, &[]);
        let builtin_dark = cx.theme().colors;
        for scheme in scheme::bundled() {
            crate::theme::apply(cx, &named(&scheme.id), None);
            let theme = cx.theme();
            assert_eq!(theme.is_dark(), scheme.dark(), "{}", scheme.id);
            assert_eq!(theme.colors.ring, theme.colors.caret, "{}", scheme.id);
            // The accent every surface draws is the one the focus ring carries.
            assert_eq!(crate::theme::accent(theme), theme.colors.ring);
            // The page is the scheme's, not ksic's dark.
            let page = scheme.colors[role::BACKGROUND];
            let [r, g, b] = page;
            assert_eq!(
                theme.colors.background,
                gpui_kit::rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).into(),
                "{}",
                scheme.id
            );
            assert_eq!(theme.radius, gpui_kit::px(0.));
            assert_eq!(theme.font_family.as_ref(), "IBM Plex Sans");
        }
        // Going back to a built-in theme leaves nothing of the last scheme behind.
        crate::theme::apply(cx, &Choice::Dark, None);
        assert_eq!(cx.theme().colors, builtin_dark);
    });
}

#[gpui_kit::test]
fn your_theme_files_are_listed_and_a_broken_one_is_named(cx: &mut TestAppContext) {
    let (handle, shell, _vault, config) = themed_shell(cx);
    let mut mine = scheme::find_bundled("nord").expect("nord");
    mine.colors[role::BACKGROUND] = [10, 20, 30];
    write(
        &config.path().join("themes/Night Shift.yaml"),
        &scheme::to_yaml(&mine, "Night shift", "me"),
    );
    write(
        &config.path().join("themes/broken.yaml"),
        "base00: \"#101010\"\n",
    );
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.open_theme_picker(window, cx));
        window.render_frame(cx);
    })
    .expect("open the picker");

    let at = row_index(&shell, "night-shift", cx);
    assert_eq!(at.section, 1, "after Built in, before the bundled groups");
    cx.update(|cx| {
        shell.update(cx, |shell, cx| shell.preview_theme(at, cx));
        assert_eq!(cx.theme().colors.background, gpui_kit::rgb(0x0a141e).into());
        let problem = shell.read(cx).theme_problems().expect("a problem line");
        assert_eq!(problem.message, "Skipped broken.yaml: base01 is missing.");
        assert_eq!(problem.tone, NoticeTone::Danger);
    });
    // Choosing it keeps the file's own colours across a restart: the id is saved, and
    // the file is found again by it.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.confirm_theme(at, window, cx));
    })
    .expect("confirm");
    assert_eq!(saved_theme(config.path()), named("night-shift"));
    cx.update(|cx| {
        crate::theme::init(cx, &named("night-shift"), &[config.path().join("themes")]);
        assert_eq!(cx.theme().colors.background, gpui_kit::rgb(0x0a141e).into());
    });
}

#[gpui_kit::test]
fn the_palette_and_the_menus_reach_the_picker_and_the_guide(cx: &mut TestAppContext) {
    let (handle, shell, _vault, _config) = themed_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("ctrl-shift-p", cx);
        window.input("theme", cx);
    })
    .expect("filter the commands");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let rows = command_rows(window);
        assert!(rows.contains(&"Choose theme".to_owned()), "{rows:?}");
        assert!(rows.contains(&"Create a theme".to_owned()), "{rows:?}");
    })
    .expect("the commands are listed");

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.close_palette(window, cx));
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.open_theme_guide(window, cx));
        window.render_frame(cx);
        assert!(window.try_find("theme-guide").is_some());
        assert!(window.try_find("theme-guide-start").is_some());
    })
    .expect("the guide opens");
}

#[gpui_kit::test]
fn start_from_this_theme_writes_a_file_that_loads_back_and_never_overwrites(
    cx: &mut TestAppContext,
) {
    let (handle, shell, _vault, config) = themed_shell(cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| {
            crate::theme::apply(cx, &named("nord"), None);
            shell.start_theme_file(cx);
            shell.start_theme_file(cx);
        });
    })
    .expect("start twice");
    let themes = config.path().join("themes");
    let loaded = crate::theme::user::load(&[themes]);
    let ids: Vec<_> = loaded.schemes.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["my-theme", "my-theme-2"]);
    assert!(loaded.problems.is_empty());
    assert_eq!(
        loaded.schemes[0].colors,
        scheme::find_bundled("nord").expect("nord").colors
    );
}

fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}

/// `cargo test --release -p app-ui --lib theme_picker_cost -- --ignored --nocapture`
///
/// What the picker costs in a headless frame: opening it, a steady frame, a typed
/// filter, one highlight step (preview + frame), and the data work under them.
#[gpui_kit::test]
#[ignore = "measurement"]
fn theme_picker_cost(cx: &mut TestAppContext) {
    use std::time::Instant;
    let ms = |from: Instant| from.elapsed().as_secs_f64() * 1000.0;

    // Data work, no window.
    let t = Instant::now();
    for _ in 0..200 {
        std::hint::black_box(scheme::bundled().count());
    }
    println!("bundled() all 373, per call: {:.3} ms", ms(t) / 200.0);
    let t = Instant::now();
    for _ in 0..200 {
        std::hint::black_box(scheme::find_bundled("zenburn"));
    }
    println!("find_bundled(last id), per call: {:.4} ms", ms(t) / 200.0);
    let nord = scheme::find_bundled("nord").expect("nord");
    let t = Instant::now();
    for _ in 0..2000 {
        std::hint::black_box(scheme::derive(std::hint::black_box(&nord)));
    }
    println!("derive(nord), per call: {:.4} ms", ms(t) / 2000.0);
    let t = Instant::now();
    for _ in 0..200 {
        for s in scheme::bundled() {
            std::hint::black_box(scheme::derive(&s));
        }
    }
    println!("derive(all 373), per pass: {:.3} ms", ms(t) / 200.0);

    {
        let (handle, shell, _vault, _config) = themed_shell(cx);
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .expect("frame");
        let (mut open, mut steady, mut step, mut stepframe) = (vec![], vec![], vec![], vec![]);
        let mut typed: [Vec<f64>; 4] = Default::default();
        let mut bare = vec![];
        let mut open_call = vec![];
        let mut build = vec![];
        for _ in 0..15 {
            let t = Instant::now();
            cx.update_window(handle, |_, window, cx| {
                shell.update(cx, |shell, cx| shell.open_theme_picker(window, cx));
                open_call.push(ms(t));
                window.render_frame(cx);
            })
            .expect("open");
            open.push(ms(t));
            let _ = &bare;
            cx.run_until_parked();
            cx.update(|cx| {
                shell.update(cx, |shell, cx| {
                    let state = shell.palette.as_ref().map(|p| p.state.clone());
                    if let Some(state) = state {
                        let t = Instant::now();
                        for _ in 0..20 {
                            std::hint::black_box(shell.theme_command(&state, cx));
                        }
                        build.push(ms(t) / 20.0);
                    }
                })
            });
            for _ in 0..3 {
                cx.update_window(handle, |_, window, cx| {
                    shell.update(cx, |_, cx| cx.notify());
                    let t = Instant::now();
                    window.render_frame(cx);
                    steady.push(ms(t));
                })
                .expect("steady");
            }
            for (qi, query) in ["n", "nord", "dark", ""].into_iter().enumerate() {
                cx.update_window(handle, |_, window, cx| {
                    shell.update(cx, |shell, cx| {
                        if let Some(p) = &shell.palette {
                            p.state.update(cx, |s, cx| s.set_query(query, window, cx));
                        }
                    });
                    let t = Instant::now();
                    window.render_frame(cx);
                    typed[qi].push(ms(t));
                })
                .expect("type");
            }
            let rows = ["nord", "dracula", "github", "zenburn", "gruvbox-dark-hard"];
            for id in rows {
                let at = row_index(&shell, id, cx);
                let t = Instant::now();
                cx.update(|cx| shell.update(cx, |shell, cx| shell.preview_theme(at, cx)));
                step.push(ms(t));
                cx.update_window(handle, |_, window, cx| {
                    let t = Instant::now();
                    window.render_frame(cx);
                    stepframe.push(ms(t));
                })
                .expect("frame");
            }
            cx.update_window(handle, |_, window, cx| {
                shell.update(cx, |shell, cx| shell.close_palette(window, cx));
                window.render_frame(cx);
                shell.update(cx, |_, cx| cx.notify());
                let t = Instant::now();
                window.render_frame(cx);
                bare.push(ms(t));
            })
            .expect("close");
        }
        // The pieces of one preview, each on its own.
        let ids = [
            "nord",
            "dracula",
            "github",
            "zenburn",
            "gruvbox-dark-hard",
            "monokai",
        ];
        cx.update(|cx| {
            let t = Instant::now();
            for i in 0..60 {
                crate::theme::apply(cx, &named(ids[i % ids.len()]), None);
            }
            println!("theme::apply (scheme), per call: {:.3} ms", ms(t) / 60.0);
            let t = Instant::now();
            for _ in 0..60 {
                gpui_kit::component::Theme::update(cx, |_| {});
            }
            println!("Theme::update(no-op), per call: {:.3} ms", ms(t) / 60.0);
            let t = Instant::now();
            for _ in 0..60 {
                gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
            }
            println!("Theme::change(same mode), per call: {:.3} ms", ms(t) / 60.0);
        });
        println!("theme_command build, median: {:.3} ms", median(build));
        println!(
            "open_theme_picker call alone, median: {:.2} ms",
            median(open_call)
        );
        println!("open picker + first frame, median: {:.2} ms", median(open));
        println!(
            "steady frame, picker open, median: {:.2} ms",
            median(steady)
        );
        for (query, samples) in ["n", "nord", "dark", ""].into_iter().zip(typed) {
            println!(
                "filter {query:?} + frame, median: {:.2} ms",
                median(samples)
            );
        }
        println!("frame, no palette, median: {:.2} ms", median(bare));
        println!("preview_theme call, median: {:.3} ms", median(step));
        println!("frame after a preview, median: {:.2} ms", median(stepframe));
    }
}
