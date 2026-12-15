//! The one file-access seam (D-0058). Desktop is plain `std::fs`; the web build swaps in
//! an in-memory vault here, because `std::fs` compiles on wasm32 but fails at run time.

pub use std::fs::*;
