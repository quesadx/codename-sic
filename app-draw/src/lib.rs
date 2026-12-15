//! Drawings: the scene model, the SVG file format that embeds it, and the editing
//! state machine behind the drawing tab.
//!
//! Pure Rust: no GPUI, no I/O. `app-ui` paints a [`Scene`] and feeds pointer and key
//! input to an [`Editor`]; `app-core` only asks [`sniff`] whether a file is ours.
//! Format and reasoning: D-0059.

mod budget;
mod clipboard;
mod doc;
mod edit;
mod geom;
mod index;
mod model;
mod svg;

pub use budget::select_outlined;
pub use clipboard::{PREFIX as CLIPBOARD_PREFIX, decode as decode_clipboard, encode as encode_clipboard};
pub use doc::Doc;
pub use edit::{
    Align, Cursor, Editor, Guide, Handle, Keyed, Mods, Request, Stencil, Style, Tool, View,
};
pub use geom::{Pt, Rect, arrow_head, simplify};
pub use model::SceneError;
pub use model::{Element, Elements, FILL_ALPHA, FONT, Id, Kind, PALETTE, STROKE, Scene, text_size};
pub use svg::{ParseError, Parsed, from_svg, sniff, to_svg, to_svg_region};
