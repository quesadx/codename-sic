//! OpenDAL WebDAV backend for [`RemoteStore`].
//!
//! The store owns one current-thread Tokio runtime and drives the async OpenDAL
//! operator from blocking calls. Callers run sync work on a background thread.
//!
//! OpenDAL 0.59.5's WebDAV service supports list, stat and conditional reads, but it
//! does not send `If-Match`/`If-None-Match` on PUT or DELETE. Those two operations send
//! the same conditional HTTP requests through the same reqwest client, because writing
//! without a condition would break the no-silent-overwrite rule. D-0030 records this.

use std::sync::Once;
use std::time::Duration;

use opendal_core::{ErrorKind, HttpTransporter, Metadata, OperationContext, Operator};
use opendal_http_transport_reqwest::ReqwestTransport;
use opendal_service_webdav::Webdav;
use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use reqwest::header::{IF_MATCH, IF_NONE_MATCH};

use crate::remote::{
    MAX_FILE_SIZE, RemoteEntry, RemoteError, RemoteFile, RemoteMeta, RemoteStore, WriteCondition,
    validate_endpoint, validate_path,
};

/// A WebDAV collection exposed through [`RemoteStore`].
pub struct WebDavStore {
    runtime: tokio::runtime::Runtime,
    operator: Operator,
    client: reqwest::Client,
    base_url: String,
    username: Option<String>,
    password: Option<String>,
}

impl std::fmt::Debug for WebDavStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print the operator, client or configuration: it carries the password.
        f.debug_struct("WebDavStore").finish_non_exhaustive()
    }
}

impl WebDavStore {
    /// Build a store for one collection.
    ///
    /// `endpoint` is the scheme, host and WebDAV base path; `root` is an optional
    /// relative collection inside it. `password` is separate from every config type so
    /// it can come from the keyring or the environment.
    pub fn open(
        endpoint: &str,
        root: &str,
        username: Option<&str>,
        password: Option<&str>,
    ) -> Result<Self, RemoteError> {
        validate_endpoint(endpoint)?;
        validate_root(root)?;
        install_ring_provider();

        let endpoint = endpoint.trim_end_matches('/');
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| RemoteError::Request {
                action: "start the WebDAV runtime",
                path: endpoint.to_owned(),
                message: error.to_string(),
            })?;
        // reqwest 0.13 registers its client with the reactor at build time.
        let client = runtime
            .block_on(async {
                reqwest::Client::builder()
                    .tls_backend_rustls()
                    .connect_timeout(Duration::from_secs(10))
                    .timeout(Duration::from_secs(60))
                    .build()
            })
            .map_err(|error| RemoteError::Request {
                action: "build the WebDAV HTTP client",
                path: endpoint.to_owned(),
                message: error.to_string(),
            })?;
        let transport = HttpTransporter::new(ReqwestTransport::new(client.clone()));
        let context = OperationContext::new().with_http_transport(transport);

        let mut builder = Webdav::default().endpoint(endpoint);
        if !root.is_empty() {
            builder = builder.root(root);
        }
        if let Some(username) = username {
            builder = builder.username(username);
        }
        if let Some(password) = password {
            builder = builder.password(password);
        }
        let operator = Operator::new(builder)
            .map(|operator| operator.with_context(context))
            .map_err(|error| RemoteError::Request {
                action: "configure the WebDAV operator",
                path: endpoint.to_owned(),
                message: error.to_string(),
            })?;

        let base_url = if root.is_empty() {
            endpoint.to_owned()
        } else {
            format!("{endpoint}/{}", encode_path(root))
        };

        Ok(Self {
            runtime,
            operator,
            client,
            base_url,
            username: username.map(str::to_owned),
            password: password.map(str::to_owned),
        })
    }

    /// Prove that the endpoint is reachable and the credentials are accepted.
    pub fn check(&self) -> Result<(), RemoteError> {
        self.list().map(|_| ())
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.base_url, encode_path(path))
    }

    fn with_auth(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.username {
            Some(username) => request.basic_auth(username, self.password.as_deref()),
            None => request,
        }
    }

    /// MKCOL the parent path, including the configured root, before a PUT.
    fn create_parent(&self, path: &str) -> Result<(), RemoteError> {
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let parent = if parent.is_empty() {
            String::new()
        } else {
            format!("{parent}/")
        };
        self.runtime
            .block_on(self.operator.create_dir(&parent))
            .map_err(|error| map_error("create the remote parent directory", path, error))
    }

    fn conditional_error(
        action: &'static str,
        path: &str,
        status: reqwest::StatusCode,
    ) -> RemoteError {
        match status {
            reqwest::StatusCode::PRECONDITION_FAILED => {
                RemoteError::ConditionFailed(path.to_owned())
            }
            reqwest::StatusCode::NOT_FOUND => RemoteError::NotFound(path.to_owned()),
            _ => RemoteError::Request {
                action,
                path: path.to_owned(),
                message: format!("HTTP {status}"),
            },
        }
    }
}

impl RemoteStore for WebDavStore {
    fn list(&self) -> Result<Vec<RemoteEntry>, RemoteError> {
        let entries = self
            .runtime
            .block_on(async { self.operator.list_with("").recursive(true).await })
            .map_err(|error| map_error("list remote files", "<root>", error))?;

        let mut result = Vec::new();
        for entry in entries {
            if !entry.metadata().is_file() {
                continue;
            }
            let path = entry.path().to_owned();
            validate_path(&path)?;
            result.push(RemoteEntry {
                path,
                size: entry.metadata().content_length(),
                etag: entry.metadata().etag().map(str::to_owned),
            });
        }
        result.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(result)
    }

    fn stat(&self, path: &str) -> Result<Option<RemoteMeta>, RemoteError> {
        validate_path(path)?;
        let metadata = match self.runtime.block_on(self.operator.stat(path)) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(map_error("stat remote file", path, error)),
        };
        if !metadata.is_file() {
            return Ok(None);
        }
        meta_from(path, &metadata).map(Some)
    }

    fn read(&self, path: &str) -> Result<RemoteFile, RemoteError> {
        validate_path(path)?;
        let Some(meta) = self.stat(path)? else {
            return Err(RemoteError::NotFound(path.to_owned()));
        };
        if meta.size > MAX_FILE_SIZE {
            return Err(RemoteError::Unsupported {
                operation: "read files larger than 32 MiB",
                path: path.to_owned(),
            });
        }

        let bytes = self
            .runtime
            .block_on(async {
                match self.operator.read_with(path).if_match(&meta.etag).await {
                    Ok(buffer) => Ok(buffer.to_vec()),
                    Err(error) if error.kind() == ErrorKind::Unsupported => {
                        // The server cannot check the ETag on GET. Read, then confirm the
                        // file did not change underneath us before handing out bytes.
                        let buffer = self.operator.read(path).await?;
                        let current = self.operator.stat(path).await?;
                        if current.etag() != Some(meta.etag.as_str()) {
                            return Err(opendal_core::Error::new(
                                ErrorKind::ConditionNotMatch,
                                "file changed during read",
                            ));
                        }
                        Ok(buffer.to_vec())
                    }
                    Err(error) => Err(error),
                }
            })
            .map_err(|error| map_error("read remote file", path, error))?;

        Ok(RemoteFile {
            bytes,
            etag: meta.etag,
        })
    }

    fn write(
        &self,
        path: &str,
        bytes: &[u8],
        condition: WriteCondition<'_>,
    ) -> Result<RemoteMeta, RemoteError> {
        validate_path(path)?;
        if bytes.len() as u64 > MAX_FILE_SIZE {
            return Err(RemoteError::Unsupported {
                operation: "write files larger than 32 MiB",
                path: path.to_owned(),
            });
        }
        self.create_parent(path)?;

        let request = self
            .client
            .put(self.url(path))
            .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
            .body(bytes.to_vec());
        let request = match condition {
            WriteCondition::CreateOnly => request.header(IF_NONE_MATCH, "*"),
            WriteCondition::IfMatch(etag) => request.header(IF_MATCH, etag),
        };
        let response = self
            .runtime
            .block_on(async { self.with_auth(request).send().await })
            .map_err(|error| RemoteError::Request {
                action: "write remote file",
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        if !response.status().is_success() {
            return Err(Self::conditional_error(
                "write remote file",
                path,
                response.status(),
            ));
        }

        // Nextcloud returns the previous ETag on PUT, so ask for the committed metadata
        // instead of trusting the response header.
        self.stat(path)?.ok_or_else(|| RemoteError::Request {
            action: "stat the remote file after writing",
            path: path.to_owned(),
            message: "the file is missing after a successful write".to_owned(),
        })
    }

    fn delete(&self, path: &str, if_match: &str) -> Result<(), RemoteError> {
        validate_path(path)?;
        let Some(meta) = self.stat(path)? else {
            return Err(RemoteError::NotFound(path.to_owned()));
        };
        if meta.etag != if_match {
            return Err(RemoteError::ConditionFailed(path.to_owned()));
        }

        let response = self
            .runtime
            .block_on(async {
                self.with_auth(
                    self.client
                        .delete(self.url(path))
                        .header(IF_MATCH, if_match),
                )
                .send()
                .await
            })
            .map_err(|error| RemoteError::Request {
                action: "delete remote file",
                path: path.to_owned(),
                message: error.to_string(),
            })?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(Self::conditional_error(
                "delete remote file",
                path,
                response.status(),
            ))
        }
    }
}

fn encode_path(path: &str) -> String {
    // Keep unreserved characters readable; encode path delimiters and `%` inside each
    // segment so a file name cannot create a new URL path.
    const PATH_SEGMENT: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'%')
        .add(b'/')
        .add(b'<')
        .add(b'>')
        .add(b'?')
        .add(b'\\')
        .add(b'`')
        .add(b'{')
        .add(b'}');
    path.split('/')
        .map(|segment| utf8_percent_encode(segment, PATH_SEGMENT).to_string())
        .collect::<Vec<_>>()
        .join("/")
}

fn meta_from(path: &str, metadata: &Metadata) -> Result<RemoteMeta, RemoteError> {
    let etag = metadata.etag().ok_or_else(|| RemoteError::Unsupported {
        operation: "ETag",
        path: path.to_owned(),
    })?;
    Ok(RemoteMeta {
        path: path.to_owned(),
        size: metadata.content_length(),
        etag: etag.to_owned(),
    })
}

fn map_error(action: &'static str, path: &str, error: opendal_core::Error) -> RemoteError {
    match error.kind() {
        ErrorKind::NotFound => RemoteError::NotFound(path.to_owned()),
        ErrorKind::ConditionNotMatch | ErrorKind::Conflict => {
            RemoteError::ConditionFailed(path.to_owned())
        }
        ErrorKind::Unsupported => RemoteError::Unsupported {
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

fn validate_root(root: &str) -> Result<(), RemoteError> {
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

/// Install the single process-wide crypto provider before the first reqwest client.
fn install_ring_provider() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_stay_relative_and_inside_the_endpoint() {
        for root in ["", "sic", "sic/vault", "notes/2026"] {
            assert!(validate_root(root).is_ok(), "{root:?}");
        }
        for root in ["/sic", "sic/", "sic//vault", "sic/../vault", "sic\\vault"] {
            assert!(validate_root(root).is_err(), "{root:?}");
        }
        for root in [" sic", "sic ", " sic/vault"] {
            assert!(validate_root(root).is_err(), "{root:?}");
        }
    }

    #[test]
    fn paths_are_percent_encoded_per_segment() {
        assert_eq!(encode_path("notes/a b.md"), "notes/a%20b.md");
        assert_eq!(encode_path("ümlaut/note.md"), "%C3%BCmlaut/note.md");
        assert!(!encode_path("a/b.md").contains("%2F"));
    }

    #[test]
    fn opendal_errors_map_to_typed_remote_errors() {
        let not_found = map_error(
            "read",
            "a.md",
            opendal_core::Error::new(ErrorKind::NotFound, "missing"),
        );
        assert!(matches!(not_found, RemoteError::NotFound(path) if path == "a.md"));

        let changed = map_error(
            "write",
            "a.md",
            opendal_core::Error::new(ErrorKind::ConditionNotMatch, "etag"),
        );
        assert!(matches!(changed, RemoteError::ConditionFailed(path) if path == "a.md"));

        let unsupported = map_error(
            "write",
            "a.md",
            opendal_core::Error::new(ErrorKind::Unsupported, "if-match"),
        );
        assert!(matches!(
            unsupported,
            RemoteError::Unsupported {
                operation: "write",
                ..
            }
        ));

        let request = map_error(
            "list",
            "<root>",
            opendal_core::Error::new(ErrorKind::PermissionDenied, "denied"),
        );
        assert!(matches!(
            request,
            RemoteError::Request { action: "list", .. }
        ));
    }

    #[test]
    fn debug_does_not_leak_configuration() {
        let store = WebDavStore::open(
            "http://127.0.0.1:1",
            "sic",
            Some("user"),
            Some("super-secret"),
        )
        .expect("store builds without connecting");
        let debug = format!("{store:?}");
        assert!(!debug.contains("super-secret"), "{debug}");
        assert!(!debug.contains("127.0.0.1"), "{debug}");
    }
}
