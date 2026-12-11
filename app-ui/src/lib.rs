//! GPUI shell for ksic.
//!
//! This is the only crate allowed to depend on GPUI. See D-0003 and M0-002.

mod calendar_view;
mod reminders;
mod shell;
mod theme;

use std::path::PathBuf;

use std::borrow::Cow;

use gpui_kit::{
    App, AppContext, Bounds, Global, SharedString, TitlebarOptions, WindowBounds, WindowOptions,
    px, size,
};

/// The kit's component icon subset plus the Lucide icons ksic's own panes use.
/// Keeping the bundle small matters more than pulling in the full catalogue.
struct AppAssets;

impl gpui_kit::AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        if path == "icons/list-todo.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/list-todo.svg"
            ))));
        }
        if path == "icons/folder-plus.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/folder-plus.svg"
            ))));
        }
        if path == "icons/git-branch.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/git-branch.svg"
            ))));
        }
        if path == "icons/gitlab.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/gitlab.svg"
            ))));
        }
        if path == "icons/sprout.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/sprout.svg"
            ))));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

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
            eprintln!("ksic: {error}");
            std::process::exit(1);
        }
    };

    let config = app_runtime::Config::load(&runtime.paths);
    let vault = startup_vault(
        std::env::args_os().nth(1).map(PathBuf::from),
        &config.settings,
    );
    let index_path = vault.as_ref().map(|path| runtime.paths.index_path(path));
    let zoom_path = Some(runtime.paths.state_dir().join("zoom"));
    let sidebar_width_path = Some(runtime.paths.state_dir().join("sidebar-width"));
    let app_paths = runtime.paths.clone();
    reminders::set_vault(vault.clone());
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx: &mut App| {
            cx.set_global(AppRuntime { _runtime: runtime });
            gpui_kit::init(cx);
            shell::init(cx, &config.keymap);
            theme::init(cx, config.settings.theme);

            let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
            let opened = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    // Below this the calendar and project headers wrap and the
                    // sidebar can no longer show a readable list.
                    window_min_size: Some(size(px(640.), px(480.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("ksic".into()),
                        ..Default::default()
                    }),
                    app_id: Some("ksic".into()),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let shell = cx.new(|cx| {
                        shell::Shell::new(
                            vault,
                            shell::ShellPaths {
                                index: index_path,
                                zoom: zoom_path,
                                sidebar_width: sidebar_width_path,
                                app: Some(app_paths),
                            },
                            window,
                            cx,
                        )
                    });
                    let weak = shell.downgrade();
                    window.on_window_should_close(cx, move |window, cx| {
                        weak.update(cx, |shell, cx| shell.can_quit(window, cx))
                            .unwrap_or(true)
                    });
                    shell
                },
            );
            cx.spawn(async move |cx| {
                if let Err(error) = opened.await {
                    eprintln!("ksic: failed to open the window: {error}");
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();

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
        };

        assert_eq!(
            startup_vault(Some("/cli".into()), &settings),
            Some("/cli".into())
        );
        assert_eq!(startup_vault(None, &settings), Some("/configured".into()));
    }
}
