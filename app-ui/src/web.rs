//! The browser entry point (D-0058): the same workspace, started on the web platform
//! with the in-memory `app_core::fs`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use app_runtime::AppPaths;
use gpui_kit::web::{CanvasFontFallback, WebBackendPreference, WebPlatform};
use gpui_kit::{Application, ApplicationHandle};

use crate::{AppAssets, startup};

/// The vault the browser opens until a remote one is loaded.
const VAULT: &str = "/vault";

const SAMPLE: [(&str, &str); 2] = [
    (
        "Welcome.md",
        include_str!("../assets/sample-vault/Welcome.md"),
    ),
    ("Ideas.md", include_str!("../assets/sample-vault/Ideas.md")),
];

thread_local! {
    // The handle must outlive `run`: dropping it would stop the app.
    static APPLICATION: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
}

/// Start ksic in the page. `base_url` is where the bundle is served from, without a
/// trailing slash; icons are fetched from `{base_url}/assets/icons/`.
pub fn run(base_url: &str) -> Result<(), String> {
    gpui_kit::platform::web_init();

    let paths = AppPaths::from_dirs(
        "/ksic/config".into(),
        "/ksic/data".into(),
        "/ksic/state".into(),
    );
    let runtime = app_runtime::init_with_paths(paths).map_err(|error| error.to_string())?;
    seed_sample_vault().map_err(|error| error.to_string())?;

    // Emoji and CJK come from the browser's own fonts; the bundled IBM Plex Sans stays
    // preferred wherever it has the glyph.
    let platform = Rc::new(WebPlatform::new_with_backend_and_font_fallback(
        false,
        WebBackendPreference::Auto,
        CanvasFontFallback::EmojiAndCjk,
    ));
    let http_client = Arc::new(platform.fetch_http_client());
    let app = Application::with_platform(platform)
        .with_http_client(http_client)
        .with_assets(AppAssets::new(base_url));
    let handle = app.run_embedded(startup(runtime, Some(VAULT.into())));
    APPLICATION.with(|application| *application.borrow_mut() = Some(handle));
    Ok(())
}

fn seed_sample_vault() -> std::io::Result<()> {
    app_core::fs::create_dir_all(VAULT)?;
    for (name, text) in SAMPLE {
        app_core::fs::write(format!("{VAULT}/{name}"), text)?;
    }
    Ok(())
}
