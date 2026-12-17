//! Link the desktop binary as a fixed-address executable on Linux (D-0070).
//!
//! A position-independent executable must have its pointer tables (vtables, `&str`
//! constants, `.data.rel.ro`) patched at every start, and each patched page becomes
//! private memory: 3.7 MB of the 14.2 MB idle `RssAnon` (docs/RAM.md, Run 14). A fixed
//! address resolves them at link time, so those pages stay clean file pages.
//! Libraries, the heap and the stack are still randomised. `KSIC_PIE=1` at build time
//! restores the position-independent link for a hardened packaging.

fn main() {
    println!("cargo:rerun-if-env-changed=KSIC_PIE");
    let linux_gnu = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux")
        && std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "gnu");
    if linux_gnu && std::env::var_os("KSIC_PIE").is_none() {
        println!("cargo:rustc-link-arg-bins=-no-pie");
    }
}
