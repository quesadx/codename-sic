//! GPUI shell for sic.
//!
//! This is the only crate allowed to depend on GPUI. See D-0003 and M0-002.

mod calendar_view;
mod reminders;
mod shell;
mod theme;

use std::path::PathBuf;

use gpui_kit::{
    App, AppContext, Bounds, Global, TitlebarOptions, WindowBounds, WindowOptions, px, size,
};

/// Keeps app-runtime's logging worker alive for the process lifetime.
struct AppRuntime {
    _runtime: app_runtime::Runtime,
}

impl Global for AppRuntime {}

fn startup_vault(cli: Option<PathBuf>, settings: &app_runtime::Settings) -> Option<PathBuf> {
    cli.or_else(|| settings.vault.clone())
}

pub fn run() {
    let runtime = match app_runtime::init() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("sic: {error}");
            std::process::exit(1);
        }
    };

    let config = app_runtime::Config::load(&runtime.paths);
    let vault = startup_vault(
        std::env::args_os().nth(1).map(PathBuf::from),
        &config.settings,
    );
    let caldav = config.settings.caldav.clone();
    let sync = config.settings.sync.clone();
    let index_path = vault.as_ref().map(|path| runtime.paths.index_path(path));
    let zoom_path = Some(runtime.paths.state_dir().join("zoom"));
    let sidebar_width_path = Some(runtime.paths.state_dir().join("sidebar-width"));
    if let Some(vault) = &vault {
        reminders::start(vault);
    }
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx: &mut App| {
            cx.set_global(AppRuntime { _runtime: runtime });
            gpui_kit::init(cx);
            shell::init(cx, &config.keymap);
            theme::init(cx, config.settings.theme);

            let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
            let opened = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("sic".into()),
                        ..Default::default()
                    }),
                    app_id: Some("sic".into()),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let shell = cx.new(|cx| {
                        shell::Shell::new(
                            vault,
                            caldav,
                            sync,
                            index_path,
                            zoom_path,
                            sidebar_width_path,
                            window,
                            cx,
                        )
                    });
                    let weak = shell.downgrade();
                    window.on_window_should_close(cx, move |_window, cx| {
                        weak.update(cx, |shell, cx| shell.can_quit(cx))
                            .unwrap_or(true)
                    });
                    shell
                },
            );
            if let Err(error) = opened {
                eprintln!("sic: failed to open the window: {error}");
                cx.quit();
            }

            cx.activate(true);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_vault_overrides_settings_and_settings_are_used_without_cli() {
        let settings = app_runtime::Settings {
            vault: Some("/configured".into()),
            theme: app_runtime::Theme::Light,
            caldav: None,
            sync: None,
        };

        assert_eq!(
            startup_vault(Some("/cli".into()), &settings),
            Some("/cli".into())
        );
        assert_eq!(startup_vault(None, &settings), Some("/configured".into()));
    }
}
