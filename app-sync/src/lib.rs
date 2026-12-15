//! Remote storage boundary and OpenDAL backends for vault sync.
//!
//! This crate has no GPUI dependency. It exchanges plain paths and byte ranges with
//! the rest of the app; secrets are passed in, never stored in config types.
// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]

pub mod secrets;
pub use secrets::{Secret, SecretError, SecretKind};

#[cfg(feature = "remote")]
mod crypto;
#[cfg(feature = "remote")]
pub mod gdrive;
#[cfg(feature = "remote")]
pub mod oauth;
#[cfg(feature = "remote")]
pub mod remote;
#[cfg(feature = "remote")]
pub mod sync;
#[cfg(feature = "remote")]
pub mod webdav;

#[cfg(feature = "remote")]
pub use gdrive::GdriveStore;
#[cfg(feature = "remote")]
pub use oauth::{
    GoogleOAuth, OAuthError, OAuthProvider, OAuthToken, Pkce, authorize, authorize_with,
};
#[cfg(feature = "remote")]
pub use remote::{
    RemoteEntry, RemoteError, RemoteFile, RemoteMeta, RemoteStore, WriteCondition, validate_path,
};
#[cfg(feature = "remote")]
pub use sync::{SyncError, SyncOptions, SyncReport, sync_vault};
#[cfg(feature = "remote")]
pub use webdav::WebDavStore;
