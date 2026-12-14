//! GPUI shell for ksic.
//!
//! This is the only crate allowed to depend on GPUI. See D-0003 and M0-002.

mod calendar_view;
mod onboarding;
mod reminders;
mod scale;
mod shell;
mod theme;

use std::path::PathBuf;

use std::borrow::Cow;

use app_runtime::AppPaths;
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Global, SharedString, TitlebarOptions, WindowBounds,
    WindowKind, WindowOptions, px, size,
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
        if path == "icons/house.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/house.svg"
            ))));
        }
        if path == "branding/ksic-original.png" {
            // The original branded icon from
            // resources/branding/ksic/original/png, tile and all.
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/branding/ksic-original.png"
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

/// What a lone `--help` / `--version` argument prints, or `None` to open a vault.
fn informational(arg: Option<&std::ffi::OsStr>) -> Option<String> {
    match arg?.to_str()? {
        "--version" | "-V" => Some(format!("ksic {}", app_core::VERSION)),
        "--help" | "-h" => Some(format!(
            "ksic {}\nUsage: ksic [VAULT_FOLDER]\n\nOpens VAULT_FOLDER, else the vault in settings.json,\nelse asks for one.\n  -h, --help     print this help\n  -V, --version  print the version",
            app_core::VERSION
        )),
        _ => None,
    }
}

pub fn run() {
    if let Some(text) = informational(std::env::args_os().nth(1).as_deref()) {
        println!("{text}");
        return;
    }
    let runtime = match app_runtime::init() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("ksic: {error}");
            std::process::exit(1);
        }
    };

    let cli_vault = std::env::args_os().nth(1).map(PathBuf::from);
    // The vault about to open supplies its own keymap and theme; the shell shows any
    // file warnings when it loads the same files.
    let config = app_runtime::Config::load_for(&runtime.paths, cli_vault.as_deref());
    let paths = runtime.paths.clone();
    let vault = startup_vault(cli_vault, &config.settings);
    let keymap = config.keymap;
    let theme = config.settings.theme;
    gpui_kit::application()
        .with_assets(AppAssets)
        .run(move |cx: &mut App| {
            cx.set_global(AppRuntime { _runtime: runtime });
            gpui_kit::init(cx);
            shell::init(cx, &keymap);
            theme::init(cx, theme);

            // A first run never builds the shell: the vault form owns its own
            // small window, then hands over to the workspace window.
            match vault {
                Some(vault) => open_workspace(vault, paths.clone(), None, cx),
                None => open_onboarding(paths, cx),
            }
            cx.activate(true);
        });
}

/// The first-run window: one form, with the workspace waiting behind it.
fn open_onboarding(paths: AppPaths, cx: &mut App) {
    let opened = gpui_kit::open_window(onboarding_options(cx), cx, move |window, cx| {
        window.set_rem_size(px(scale::BASE_PX));
        let workspace_paths = paths.clone();
        cx.new(|cx| {
            onboarding::Onboarding::new(
                paths,
                move |vault, window, cx| {
                    open_workspace(
                        vault,
                        workspace_paths.clone(),
                        Some(window.window_handle()),
                        cx,
                    );
                },
                window,
                cx,
            )
        })
    });
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            eprintln!("ksic: failed to open the setup window: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

/// Open the full shell for `vault`, closing the setup window once it is up.
fn open_workspace(
    vault: PathBuf,
    paths: AppPaths,
    onboarding: Option<AnyWindowHandle>,
    cx: &mut App,
) {
    crate::reminders::set_vault(Some(vault.clone()));
    let index_path = Some(paths.index_path(&vault));
    let zoom_path = Some(paths.state_dir().join("zoom"));
    let sidebar_width_path = Some(paths.state_dir().join("sidebar-width"));
    let opened = gpui_kit::open_window(workspace_options(cx), cx, move |window, cx| {
        let shell = cx.new(|cx| {
            shell::Shell::new(
                Some(vault),
                shell::ShellPaths {
                    index: index_path,
                    zoom: zoom_path,
                    sidebar_width: sidebar_width_path,
                    app: Some(paths),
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
    });
    cx.spawn(async move |cx| match opened.await {
        Ok(_) => {
            // Close the setup window only after the workspace is visible, so the
            // app never loses its last window mid-transition.
            if let Some(onboarding) = onboarding {
                let _ = onboarding.update(cx, |_, window, _| window.remove_window());
            }
        }
        Err(error) => {
            eprintln!("ksic: failed to open the window: {error}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

fn workspace_options(cx: &mut App) -> WindowOptions {
    let bounds = Bounds::centered(
        None,
        size(px(scale::WORKSPACE_W), px(scale::WORKSPACE_H)),
        cx,
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // Below this the calendar and project headers wrap and the
        // sidebar can no longer show a readable list.
        window_min_size: Some(size(px(scale::WORKSPACE_MIN_W), px(scale::WORKSPACE_MIN_H))),
        titlebar: Some(TitlebarOptions {
            title: Some("ksic".into()),
            ..Default::default()
        }),
        app_id: Some("ksic".into()),
        ..Default::default()
    }
}

fn onboarding_options(cx: &mut App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(scale::SETUP_W), px(scale::SETUP_H)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // One form, so the window opens at a comfortable measure and can be
        // resized down to the column it holds. The dialog kind still tells
        // window managers to float setup instead of tiling it, and the form
        // stops at `SETUP_COLUMN`, so a wider window adds background rather
        // than stretching the fields.
        // shortcut: GPUI exposes no max window size hint; upgrade when it does.
        window_min_size: Some(size(px(scale::SETUP_MIN_W), px(scale::SETUP_MIN_H))),
        is_resizable: true,
        kind: WindowKind::Dialog,
        titlebar: Some(TitlebarOptions {
            title: Some("ksic".into()),
            ..Default::default()
        }),
        app_id: Some("ksic".into()),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_and_version_print_instead_of_opening_a_vault() {
        use std::ffi::OsStr;
        assert!(
            informational(Some(OsStr::new("--version")))
                .is_some_and(|text| text.starts_with("ksic "))
        );
        assert!(informational(Some(OsStr::new("-h"))).is_some_and(|text| text.contains("Usage")));
        assert_eq!(informational(Some(OsStr::new("/notes"))), None);
        assert_eq!(informational(None), None);
    }

    #[test]
    fn cli_vault_overrides_settings_and_settings_are_used_without_cli() {
        let settings = app_runtime::Settings {
            vault: Some("/configured".into()),
            theme: app_runtime::Theme::Light,
            ..Default::default()
        };

        assert_eq!(
            startup_vault(Some("/cli".into()), &settings),
            Some("/cli".into())
        );
        assert_eq!(startup_vault(None, &settings), Some("/configured".into()));
    }
}
