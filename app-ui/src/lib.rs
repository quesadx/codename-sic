//! GPUI shell for ksic.
//!
//! This is the only crate allowed to depend on GPUI. See D-0003 and M0-002.
// Tests run on the desktop only; D-0058 limits apply to code the web build runs.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod calendar_view;
mod onboarding;
mod reminders;
mod scale;
mod shell;
mod theme;
mod vulkan_pin;
mod wake;
#[cfg(target_family = "wasm")]
pub mod web;
mod window_chrome;

use std::path::PathBuf;

use std::borrow::Cow;

use app_runtime::AppPaths;
use gpui_kit::{
    AnyWindowHandle, App, AppContext, Bounds, Global, Pixels, SharedString, TitlebarOptions,
    WindowBounds, WindowKind, WindowOptions, point, px, size,
};

/// The kit's component icon subset plus the Lucide icons ksic's own panes use.
/// Keeping the bundle small matters more than pulling in the full catalogue.
// The kit's icons: built in on desktop, fetched from `{endpoint}/assets/icons/` on web,
// where the bundle serves them from its own origin (D-0058).
struct AppAssets(gpui_kit::assets::Assets);

impl AppAssets {
    fn new(endpoint: &str) -> Self {
        Self(gpui_kit::assets::Assets::new(endpoint.to_owned()))
    }
}

impl gpui_kit::AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        if path == "icons/folder-plus.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/folder-plus.svg"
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
        if path == "icons/square.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/square.svg"
            ))));
        }
        if path == "icons/circle.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/circle.svg"
            ))));
        }
        if path == "icons/diamond.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/diamond.svg"
            ))));
        }
        if path == "icons/minus.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/minus.svg"
            ))));
        }
        if path == "icons/move-up-right.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/move-up-right.svg"
            ))));
        }
        if path == "icons/pencil.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/pencil.svg"
            ))));
        }
        if path == "icons/type.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/type.svg"
            ))));
        }
        if path == "icons/undo-2.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/undo-2.svg"
            ))));
        }
        if path == "icons/redo-2.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/redo-2.svg"
            ))));
        }
        if path == "icons/copy.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/copy.svg"
            ))));
        }
        if path == "icons/mouse-pointer-2.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/mouse-pointer-2.svg"
            ))));
        }
        if path == "icons/pen-line.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/pen-line.svg"
            ))));
        }
        if path == "icons/trash.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/trash.svg"
            ))));
        }
        if path == "icons/hand.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/hand.svg"
            ))));
        }
        if path == "icons/eraser.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/eraser.svg"
            ))));
        }
        if path == "icons/square-round-corner.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/square-round-corner.svg"
            ))));
        }
        if path == "icons/spline.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/spline.svg"
            ))));
        }
        if path == "icons/corner-down-right.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/corner-down-right.svg"
            ))));
        }
        if path == "icons/triangle-right.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/triangle-right.svg"
            ))));
        }
        if path == "icons/circle-small.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/circle-small.svg"
            ))));
        }
        if path == "icons/text-align-start.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/text-align-start.svg"
            ))));
        }
        if path == "icons/text-align-center.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/text-align-center.svg"
            ))));
        }
        if path == "icons/text-align-end.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/text-align-end.svg"
            ))));
        }
        if path == "icons/square-slash.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/square-slash.svg"
            ))));
        }
        if path == "icons/slash.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/slash.svg"
            ))));
        }
        if path == "icons/grid-2x2.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/grid-2x2.svg"
            ))));
        }
        if path == "icons/bring-to-front.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/bring-to-front.svg"
            ))));
        }
        if path == "icons/send-to-back.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/send-to-back.svg"
            ))));
        }
        if path == "icons/file-image.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-image.svg"
            ))));
        }
        if path == "icons/file-code.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-code.svg"
            ))));
        }
        if path == "icons/file-braces.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-braces.svg"
            ))));
        }
        if path == "icons/file-music.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-music.svg"
            ))));
        }
        if path == "icons/file-video-camera.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-video-camera.svg"
            ))));
        }
        if path == "icons/file-archive.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-archive.svg"
            ))));
        }
        if path == "icons/file-spreadsheet.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-spreadsheet.svg"
            ))));
        }
        if path == "icons/file-key.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-key.svg"
            ))));
        }
        if path == "icons/file-type.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/file-type.svg"
            ))));
        }
        if path == "icons/plus.svg" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/icons/plus.svg"
            ))));
        }
        if path == "branding/ksic-original.png" {
            // The original branded icon from
            // resources/branding/ksic/original/png, tile and all.
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/branding/ksic-original.png"
            ))));
        }
        self.0.load(path)
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        self.0.list(path)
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
    vulkan_pin::pin();
    let runtime = match app_runtime::init() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("ksic: {error}");
            std::process::exit(1);
        }
    };

    let cli_vault = std::env::args_os().nth(1).map(PathBuf::from);
    gpui_kit::application()
        .with_assets(AppAssets::new(""))
        .run(startup(runtime, cli_vault));
}

/// What runs once the platform is up: the shared start of the desktop and web builds.
fn startup(
    runtime: app_runtime::Runtime,
    cli_vault: Option<PathBuf>,
) -> impl FnOnce(&mut App) + 'static {
    // The vault about to open supplies its own keymap and theme; the shell shows any
    // file warnings when it loads the same files.
    let config = app_runtime::Config::load_for(&runtime.paths, cli_vault.as_deref());
    let paths = runtime.paths.clone();
    let vault = startup_vault(cli_vault, &config.settings);
    let keymap = config.keymap;
    let theme = config.settings.theme;
    let theme_dirs = paths.theme_dirs(vault.as_deref());
    move |cx: &mut App| {
        cx.set_global(AppRuntime { _runtime: runtime });
        theme::load_fonts(cx);
        gpui_kit::init(cx);
        shell::init(cx, &keymap);
        theme::init(cx, &theme, &theme_dirs);

        // A first run never builds the shell: the vault form owns its own
        // small window, then hands over to the workspace window.
        match vault {
            Some(vault) => open_workspace(vault, paths.clone(), None, cx),
            None => open_onboarding(paths, cx),
        }
        cx.activate(true);
    }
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
    let saved = app_core::fs::read_to_string(paths.state_dir().join("window"))
        .ok()
        .and_then(|text| parse_window(&text));
    let opened = gpui_kit::open_window(workspace_options(saved, cx), cx, move |window, cx| {
        let shell = cx.new(|cx| {
            shell::Shell::new(
                Some(vault),
                shell::ShellPaths {
                    index: index_path,
                    zoom: zoom_path,
                    sidebar_width: sidebar_width_path,
                    app: Some(paths),
                    welcome: true,
                },
                window,
                cx,
            )
        });
        let weak = shell.downgrade();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |shell, cx| shell.can_close_window(window, cx))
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

fn workspace_options(saved: Option<WindowBounds>, cx: &mut App) -> WindowOptions {
    let displays: Vec<_> = cx
        .displays()
        .iter()
        .map(|display| display.bounds())
        .collect();
    let bounds = saved
        .and_then(|saved| fitted(saved, &displays))
        .unwrap_or_else(|| {
            WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(scale::WORKSPACE_W), px(scale::WORKSPACE_H)),
                cx,
            ))
        });
    workspace_options_at(bounds, cx)
}

/// Workspace window options at explicit bounds, for a window opened from a tab.
pub(crate) fn workspace_options_at(bounds: WindowBounds, _cx: &mut App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(bounds),
        // Below this the calendar and project headers wrap and the
        // sidebar can no longer show a readable list.
        window_min_size: Some(size(px(scale::WORKSPACE_MIN_W), px(scale::WORKSPACE_MIN_H))),
        titlebar: Some(TitlebarOptions {
            title: Some("ksic".into()),
            ..Default::default()
        }),
        app_id: Some("ksic".into()),
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui_kit::WindowDecorations::Client),
        ..Default::default()
    }
}

/// The workspace window as `<windowed|maximized> x y width height` in logical pixels.
/// Full screen is saved as its windowed bounds, so the app never reopens covering
/// the screen.
pub(crate) fn window_text(bounds: WindowBounds) -> String {
    let (kind, bounds) = match bounds {
        WindowBounds::Maximized(bounds) => ("maximized", bounds),
        WindowBounds::Windowed(bounds) | WindowBounds::Fullscreen(bounds) => ("windowed", bounds),
    };
    format!(
        "{kind} {} {} {} {}\n",
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height)
    )
}

fn parse_window(text: &str) -> Option<WindowBounds> {
    let mut parts = text.split_whitespace();
    let kind = parts.next()?;
    let mut number = || {
        parts
            .next()?
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
    };
    let (x, y, width, height) = (number()?, number()?, number()?, number()?);
    let bounds = Bounds::new(point(px(x), px(y)), size(px(width), px(height)));
    match kind {
        "windowed" => Some(WindowBounds::Windowed(bounds)),
        "maximized" => Some(WindowBounds::Maximized(bounds)),
        _ => None,
    }
}

/// Saved bounds that still fit: at least the minimum size, starting on a display and
/// no larger than it. A monitor that was unplugged or shrank falls back to the default.
fn fitted(saved: WindowBounds, displays: &[Bounds<Pixels>]) -> Option<WindowBounds> {
    let bounds = saved.get_bounds();
    let min = size(px(scale::WORKSPACE_MIN_W), px(scale::WORKSPACE_MIN_H));
    let fits = bounds.size.width >= min.width
        && bounds.size.height >= min.height
        && displays.iter().any(|display| {
            display.contains(&bounds.origin)
                && bounds.size.width <= display.size.width
                && bounds.size.height <= display.size.height
        });
    fits.then_some(saved)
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
        #[cfg(target_os = "linux")]
        window_decorations: Some(gpui_kit::WindowDecorations::Client),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tree_icon_is_bundled() {
        use gpui_kit::AssetSource as _;
        let assets = AppAssets::new("");
        for path in [
            "icons/folder.svg",
            "icons/folder-open.svg",
            "icons/file.svg",
            "icons/file-text.svg",
            "icons/pen-line.svg",
            "icons/calendar.svg",
            "icons/file-image.svg",
            "icons/file-code.svg",
            "icons/file-braces.svg",
            "icons/file-music.svg",
            "icons/file-video-camera.svg",
            "icons/file-archive.svg",
            "icons/file-spreadsheet.svg",
            "icons/file-key.svg",
            "icons/file-type.svg",
            "icons/plus.svg",
        ] {
            assert!(
                assets.load(path).ok().flatten().is_some(),
                "{path} is missing"
            );
        }
    }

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
    fn a_saved_window_round_trips_and_restores_only_where_it_fits() {
        let saved = WindowBounds::Windowed(Bounds::new(
            point(px(100.), px(50.)),
            size(px(1000.), px(700.)),
        ));
        assert_eq!(parse_window(&window_text(saved)), Some(saved));
        let maximized = WindowBounds::Maximized(saved.get_bounds());
        assert_eq!(parse_window(&window_text(maximized)), Some(maximized));
        // Full screen comes back as a window.
        let full = WindowBounds::Fullscreen(saved.get_bounds());
        assert_eq!(parse_window(&window_text(full)), Some(saved));
        assert_eq!(parse_window("windowed 1 2 three 4"), None);
        assert_eq!(parse_window("windowed 1 2 NaN 4"), None);
        assert_eq!(parse_window(""), None);

        let display = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
        assert_eq!(fitted(saved, &[display]), Some(saved));
        // Off every display, too large for it, below the minimum, or no display.
        let off = WindowBounds::Windowed(Bounds::new(
            point(px(3000.), px(0.)),
            size(px(1000.), px(700.)),
        ));
        assert_eq!(fitted(off, &[display]), None);
        let large = WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(2500.), px(700.)),
        ));
        assert_eq!(fitted(large, &[display]), None);
        let tiny =
            WindowBounds::Windowed(Bounds::new(point(px(0.), px(0.)), size(px(200.), px(100.))));
        assert_eq!(fitted(tiny, &[display]), None);
        assert_eq!(fitted(saved, &[]), None);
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
