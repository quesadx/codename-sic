//! Remote storage boundary and OpenDAL backends for vault sync.
//!
//! This crate has no GPUI dependency. It exchanges plain paths and byte ranges with
//! the rest of the app; secrets are passed in, never stored in config types.

pub mod remote;
pub mod webdav;

pub use remote::{
    RemoteEntry, RemoteError, RemoteFile, RemoteMeta, RemoteStore, WriteCondition, validate_path,
};
pub use webdav::WebDavStore;
