use super::*;

fn welcome_shell(
    vault: &Path,
    config_root: &Path,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>, AppPaths) {
    let app = AppPaths::from_dirs(
        config_root.join("config"),
        config_root.join("data"),
        config_root.join("state"),
    );
    let (handle, shell) = open_shell_with_paths(
        Some(vault.to_path_buf()),
        ShellPaths {
            app: Some(app.clone()),
            welcome: true,
            ..Default::default()
        },
        cx,
    );
    (handle, shell, app)
}

fn progress(window: &Window) -> String {
    window
        .find("welcome-progress")
        .label()
        .expect("progress label")
        .to_owned()
}

#[gpui_kit::test]
fn welcome_opens_once_marks_seen_and_help_replays_it(cx: &mut TestAppContext) {
    let vault = fixture_vault();
    let config = tempfile::tempdir().expect("temp config");
    let before = fs::read_to_string(vault.path().join("alpha.md")).expect("alpha");

    let (handle, _, app) = welcome_shell(vault.path(), config.path(), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("welcome-guide").is_some());
        assert_eq!(progress(window), "Step 1 of 4");
        assert!(!app.welcome_seen());
        window.click("welcome-skip", cx);
        window.render_frame(cx);
        assert!(window.try_find("welcome-guide").is_none());
    })
    .expect("skip the welcome guide");
    assert!(app.welcome_seen());
    assert_eq!(
        fs::read_to_string(vault.path().join("alpha.md")).expect("alpha"),
        before
    );

    // The marker stops the next launch from opening it again.
    let (handle, _, _) = welcome_shell(vault.path(), config.path(), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("welcome-guide").is_none());
    })
    .expect("second launch is quiet");

    // Help replays it from the start, ignoring the marker.
    reveal_menu_bar(handle, cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("menu-help", cx);
        window.render_frame(cx);
        assert_eq!(menu_rows(window), ["Show welcome guide"]);
        window.click("menu-help-welcome", cx);
        window.render_frame(cx);
        assert!(window.try_find("welcome-guide").is_some());
        assert_eq!(progress(window), "Step 1 of 4");
        window.click("welcome-next", cx);
        window.render_frame(cx);
        assert_eq!(progress(window), "Step 2 of 4");
    })
    .expect("help replays the guide");
}

#[gpui_kit::test]
fn welcome_steps_are_live_and_nothing_writes_the_vault(cx: &mut TestAppContext) {
    let vault = fixture_vault();
    let config = tempfile::tempdir().expect("temp config");
    let alpha = fs::read_to_string(vault.path().join("alpha.md")).expect("alpha");
    let zeta = fs::read_to_string(vault.path().join("zeta.md")).expect("zeta");

    let (handle, _, app) = welcome_shell(vault.path(), config.path(), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(progress(window), "Step 1 of 4");
        assert_eq!(window.find("welcome-step-title").label(), Some("Notes"));
        assert_eq!(window.find("welcome-note-mode").label(), Some("Live"));
        window.click("welcome-note-mode", cx);
        window.render_frame(cx);
        assert_eq!(window.find("welcome-note-mode").label(), Some("Source"));
        window.click("welcome-note-mode", cx);
        window.render_frame(cx);
        assert_eq!(window.find("welcome-note-mode").label(), Some("Reading"));

        window.click("welcome-next", cx);
        window.render_frame(cx);
        assert_eq!(progress(window), "Step 2 of 4");
        assert_eq!(window.find("welcome-step-title").label(), Some("Capture"));
        assert!(
            window
                .find("welcome-capture-preview")
                .label()
                .is_some_and(|label| label.contains("Task")),
            "the prefilled task parses as a task"
        );
        window.click("welcome-example-event", cx);
        window.render_frame(cx);
        assert!(
            window
                .find("welcome-capture-preview")
                .label()
                .is_some_and(|label| label.contains("Event")),
            "the event example parses as an event"
        );
        window.click("welcome-example-task", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("welcome-capture-toggle").label(),
            Some("Mark demo task done")
        );
        window.click("welcome-capture-toggle", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("welcome-capture-toggle").label(),
            Some("Mark demo task open")
        );
        window.click("welcome-next", cx);
        window.render_frame(cx);
        assert_eq!(progress(window), "Step 3 of 4");
        assert_eq!(window.find("welcome-step-title").label(), Some("Calendar"));
        let today = jiff::ZonedDateTime::now().date();
        let tomorrow = today.tomorrow().expect("tomorrow");
        window.click(format!("welcome-calendar-day-{tomorrow}"), cx);
        window.render_frame(cx);
        assert!(
            window
                .find("welcome-calendar-detail")
                .label()
                .is_some_and(|label| label.contains("Nothing on this day"))
        );
        window.click(format!("welcome-calendar-day-{today}"), cx);
        window.render_frame(cx);
        assert!(
            window
                .find("welcome-calendar-detail")
                .label()
                .is_some_and(|label| label.contains("Exam"))
        );

        window.click("welcome-next", cx);
        window.render_frame(cx);
        assert_eq!(progress(window), "Step 4 of 4");
        assert_eq!(window.find("welcome-step-title").label(), Some("Garden"));
        assert!(
            window
                .find("welcome-garden")
                .label()
                .is_some_and(|label| label.contains("6 plants")),
            "the garden miniature is painted"
        );
        assert!(window.try_find("welcome-garden-legend").is_some());
        window.click("welcome-next", cx);
        window.render_frame(cx);
        assert!(window.try_find("welcome-guide").is_none());
    })
    .expect("walk the live guide");
    assert!(app.welcome_seen());
    assert_eq!(
        fs::read_to_string(vault.path().join("alpha.md")).expect("alpha"),
        alpha
    );
    assert_eq!(
        fs::read_to_string(vault.path().join("zeta.md")).expect("zeta"),
        zeta
    );
}

#[gpui_kit::test]
fn welcome_capture_stage_parses_typing_and_keeps_enter_local(cx: &mut TestAppContext) {
    let vault = fixture_vault();
    let config = tempfile::tempdir().expect("temp config");
    let (handle, _, _) = welcome_shell(vault.path(), config.path(), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("welcome-next", cx);
        window.render_frame(cx);
        window.click("welcome-capture-toggle", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("welcome-capture-toggle").label(),
            Some("Mark demo task open")
        );
        window.click("welcome-capture-input", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("welcome-capture-input").focused(),
            Some(true),
            "clicking the demo input focuses it"
        );
        window.input("Read chapter 4", cx);
    })
    .expect("type into the demo input");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window
                .find("welcome-capture-input")
                .value()
                .is_some_and(|value| value.contains("Read chapter 4")),
            "typing changes the demo input"
        );
        assert_eq!(
            window.find("welcome-capture-toggle").label(),
            Some("Mark demo task done"),
            "a new line starts an open task"
        );
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            progress(window),
            "Step 2 of 4",
            "Enter inside the demo input stays in the input"
        );
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            window.try_find("welcome-guide").is_none(),
            "Escape still dismisses from the demo input"
        );
    })
    .expect("typing resets the demo task and Enter stays local");
}

#[gpui_kit::test]
fn welcome_enter_advances_and_escape_marks_it_seen(cx: &mut TestAppContext) {
    let vault = fixture_vault();
    let config = tempfile::tempdir().expect("temp config");
    let (handle, _, app) = welcome_shell(vault.path(), config.path(), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        for step in 2..=4 {
            window.press("enter", cx);
            window.render_frame(cx);
            assert_eq!(progress(window), format!("Step {step} of 4"));
        }
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(window.try_find("welcome-guide").is_none());
    })
    .expect("enter walks and finishes");
    assert!(app.welcome_seen());

    // A fresh state directory: Escape also dismisses and marks the guide seen.
    let config = tempfile::tempdir().expect("temp config");
    let (handle, _, app) = welcome_shell(vault.path(), config.path(), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("welcome-guide").is_none());
    })
    .expect("escape dismisses");
    assert!(app.welcome_seen());
}
