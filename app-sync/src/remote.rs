//! The backend-independent remote file operations used by vault sync.

/// Maximum file size the store will read or write. Notes are small; this only stops a
/// runaway attachment from being buffered in memory.
pub const MAX_FILE_SIZE: u64 = 32 * 1024 * 1024;

/// One file returned by [`RemoteStore::list`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteEntry {
    /// `/`-separated path relative to the store root.
    pub path: String,
    pub size: u64,
    /// Kept verbatim, including quotes or a weak-validator prefix.
    pub etag: Option<String>,
}

/// Metadata for a file that was read, written or asked for by path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteMeta {
    pub path: String,
    pub size: u64,
    /// Required: a write without a usable ETag is unsafe and is reported as
    /// [`RemoteError::Unsupported`].
    pub etag: String,
}

/// The exact bytes and ETag of one remote read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteFile {
    pub bytes: Vec<u8>,
    pub etag: String,
}

/// A write is always conditional. There is deliberately no unconditional variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteCondition<'a> {
    /// Succeed only when the path does not exist yet.
    CreateOnly,
    /// Succeed only when the current ETag equals this value.
    IfMatch(&'a str),
}

/// Blocking remote file operations.
///
/// Implementations may drive async HTTP internally; callers run sync work off the UI
/// thread. Paths are validated with [`validate_path`] before every operation.
pub trait RemoteStore {
    /// Every file under the configured root, recursively.
    fn list(&self) -> Result<Vec<RemoteEntry>, RemoteError>;

    /// `None` when the file does not exist; directories are not files.
    fn stat(&self, path: &str) -> Result<Option<RemoteMeta>, RemoteError>;

    fn read(&self, path: &str) -> Result<RemoteFile, RemoteError>;

    fn write(
        &self,
        path: &str,
        bytes: &[u8],
        condition: WriteCondition<'_>,
    ) -> Result<RemoteMeta, RemoteError>;

    /// Delete only when the current ETag equals `if_match`.
    fn delete(&self, path: &str, if_match: &str) -> Result<(), RemoteError>;
}

#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error("invalid WebDAV endpoint: {0:?}")]
    InvalidEndpoint(String),
    #[error("invalid remote path: {0:?}")]
    InvalidPath(String),
    #[error("remote file not found: {0}")]
    NotFound(String),
    #[error("remote file changed since it was read: {0}")]
    ConditionFailed(String),
    #[error("remote server does not support {operation} for {path:?}")]
    Unsupported {
        operation: &'static str,
        path: String,
    },
    #[error("failed to {action} {path:?}: {message}")]
    Request {
        action: &'static str,
        path: String,
        message: String,
    },
}

/// Translate an OpenDAL service error into the store's typed errors.
pub(crate) fn map_error(
    action: &'static str,
    path: &str,
    error: opendal_core::Error,
) -> RemoteError {
    match error.kind() {
        opendal_core::ErrorKind::NotFound => RemoteError::NotFound(path.to_owned()),
        opendal_core::ErrorKind::ConditionNotMatch | opendal_core::ErrorKind::Conflict => {
            RemoteError::ConditionFailed(path.to_owned())
        }
        opendal_core::ErrorKind::Unsupported => RemoteError::Unsupported {
            operation: action,
            path: path.to_owned(),
        },
        _ => RemoteError::Request {
            action,
            path: path.to_owned(),
            message: error.to_string(),
        },
    }
}

/// Validate a path before it can become a local file name or a remote key.
pub fn validate_path(path: &str) -> Result<(), RemoteError> {
    let invalid = || RemoteError::InvalidPath(path.to_owned());
    if path.is_empty() || path.len() > 1024 {
        return Err(invalid());
    }
    // OpenDAL trims the whole path before every request; a raw WebDAV write does not,
    // so a leading/trailing space would address two different files.
    if path.trim() != path {
        return Err(invalid());
    }
    if path.starts_with('/') || path.ends_with('/') || path.contains('\\') {
        return Err(invalid());
    }
    if path.chars().any(char::is_control) {
        return Err(invalid());
    }
    for segment in path.split('/') {
        if segment.is_empty() || matches!(segment, "." | "..") {
            return Err(invalid());
        }
    }
    Ok(())
}

/// Validate an optional store root: relative, no dot segments and no trailing slash.
pub fn validate_root(root: &str) -> Result<(), RemoteError> {
    if root.is_empty() {
        return Ok(());
    }
    // Same normalization rule as `validate_path`: OpenDAL trims the root.
    if root.trim() != root || root.starts_with('/') || root.ends_with('/') || root.contains('\\') {
        return Err(RemoteError::InvalidPath(root.to_owned()));
    }
    for segment in root.split('/') {
        if segment.is_empty() || matches!(segment, "." | "..") {
            return Err(RemoteError::InvalidPath(root.to_owned()));
        }
    }
    Ok(())
}

/// Accept only absolute HTTP(S) endpoints without embedded credentials.
pub fn validate_endpoint(endpoint: &str) -> Result<(), RemoteError> {
    let invalid = || RemoteError::InvalidEndpoint(redact_userinfo(endpoint));
    let rest = endpoint
        .strip_prefix("http://")
        .or_else(|| endpoint.strip_prefix("https://"))
        .ok_or_else(invalid)?;
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.is_empty()
        || authority.contains('@')
        || endpoint.contains(['?', '#'])
        || rest.contains(char::is_whitespace)
        || rest.chars().any(char::is_control)
    {
        return Err(invalid());
    }
    Ok(())
}

/// Keep `user:password@` out of an error the UI may show.
fn redact_userinfo(endpoint: &str) -> String {
    let Some((scheme, rest)) = endpoint.split_once("://") else {
        return endpoint.to_owned();
    };
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let Some((_, host)) = authority.rsplit_once('@') else {
        return endpoint.to_owned();
    };
    let mut redacted = format!("{scheme}://<redacted>@{host}");
    if !path.is_empty() {
        redacted.push('/');
        redacted.push_str(path);
    }
    redacted
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake;

    impl RemoteStore for Fake {
        fn list(&self) -> Result<Vec<RemoteEntry>, RemoteError> {
            Ok(Vec::new())
        }
        fn stat(&self, _path: &str) -> Result<Option<RemoteMeta>, RemoteError> {
            Ok(None)
        }
        fn read(&self, path: &str) -> Result<RemoteFile, RemoteError> {
            Ok(RemoteFile {
                bytes: Vec::new(),
                etag: format!("{path}-etag"),
            })
        }
        fn write(
            &self,
            path: &str,
            _bytes: &[u8],
            _condition: WriteCondition<'_>,
        ) -> Result<RemoteMeta, RemoteError> {
            Ok(RemoteMeta {
                path: path.to_owned(),
                size: 0,
                etag: "\"fake\"".to_owned(),
            })
        }
        fn delete(&self, _path: &str, _if_match: &str) -> Result<(), RemoteError> {
            Ok(())
        }
    }

    #[test]
    fn the_trait_is_object_safe() {
        let store: Box<dyn RemoteStore> = Box::new(Fake);
        assert!(store.list().expect("fake list").is_empty());
    }

    #[test]
    fn valid_paths_pass() {
        for path in ["a.md", "notes/a.md", "a b/c-d_1.md", "ümlaut/note.md"] {
            assert!(validate_path(path).is_ok(), "{path}");
        }
    }

    #[test]
    fn traversal_and_non_relative_paths_are_rejected() {
        for path in [
            "",
            "/a.md",
            "a/",
            "a//b.md",
            "a/./b.md",
            "a/../b.md",
            "../b.md",
            "a\\b.md",
            "a/\0b.md",
            "a\nb.md",
            " notes.md",
            "notes.md ",
        ] {
            assert!(validate_path(path).is_err(), "{path:?}");
        }
    }

    #[test]
    fn endpoints_need_http_and_a_host_without_credentials() {
        assert!(validate_endpoint("http://127.0.0.1:8080").is_ok());
        assert!(validate_endpoint("https://cloud.example/remote.php/dav").is_ok());
        for endpoint in [
            "",
            "cloud.example",
            "ftp://cloud.example",
            "http://",
            "http:///path",
            "http://user:pass@cloud.example",
            "http://cloud example",
            "https://cloud.example/dav?token=x",
            "https://cloud.example/dav#fragment",
            "https://cloud.example/dav path",
        ] {
            assert!(validate_endpoint(endpoint).is_err(), "{endpoint:?}");
        }
    }

    #[test]
    fn endpoint_errors_do_not_echo_credentials() {
        for (endpoint, secret) in [
            ("http://user:secret@cloud.example/dav", "secret"),
            ("http://user:p@ss@cloud.example/dav", "p@ss"),
        ] {
            let Err(RemoteError::InvalidEndpoint(message)) = validate_endpoint(endpoint) else {
                panic!("accepted {endpoint}");
            };
            assert!(!message.contains(secret), "{message}");
            assert!(message.contains("cloud.example"), "{message}");
        }
    }
}
