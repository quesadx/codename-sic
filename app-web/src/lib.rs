//! ksic in the browser (D-0058). All behaviour lives in `app-ui`; this crate only
//! exports the entry point to JavaScript, so no GPUI type appears here.
#![cfg(target_family = "wasm")]

use wasm_bindgen::prelude::*;

/// Called once by the page after the module is instantiated. `base_url` is the
/// directory the page was served from, without a trailing slash.
#[wasm_bindgen]
pub fn run(base_url: &str) -> Result<(), JsError> {
    console_error_panic_hook::set_once();
    app_ui::web::run(base_url).map_err(|error| JsError::new(&error))
}
