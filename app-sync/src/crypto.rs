//! Process-wide TLS crypto provider for every reqwest client in this crate.

use std::sync::Once;

/// Install the ring provider before the first reqwest client is built.
pub(crate) fn install_ring_provider() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}
