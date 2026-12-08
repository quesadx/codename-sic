//! OpenDAL Google Drive backend for [`RemoteStore`].
//!
//! Google Drive v3 exposes `modifiedTime` but no ETag, and OpenDAL 0.59.5's gdrive
//! service has no conditional write. The store uses `modifiedTime` as the version
//! string and checks it immediately before every write or delete. That guard is not
//! atomic; see D-0033. Real Drive sync also needs app credentials and Google's scope
//! review.

use std::time::Duration;

use opendal_core::{ErrorKind, HttpTransporter, Metadata, OperationContext, Operator};
use opendal_http_transport_reqwest::ReqwestTransport;
use opendal_service_gdrive::Gdrive;

use crate::crypto::install_ring_provider;
use crate::remote::{
    MAX_FILE_SIZE, RemoteEntry, RemoteError, RemoteFile, RemoteMeta, RemoteStore, WriteCondition,
    map_error, validate_path, validate_root,
};

/// A Google Drive folder exposed through [`RemoteStore`].
pub struct GdriveStore {
    runtime: tokio::runtime::Runtime,
    operator: Operator,
}

impl std::fmt::Debug for GdriveStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The operator carries the access token; never print it.
        formatter
            .debug_struct("GdriveStore")
            .finish_non_exhaustive()
    }
}

impl GdriveStore {
    /// Build a store for one folder with one access token.
    pub fn open(root: &str, access_token: &str) -> Result<Self, RemoteError> {
        validate_root(root)?;
        if access_token.trim().is_empty() {
            return Err(RemoteError::Request {
                action: "configure the Google Drive operator",
                path: root.to_owned(),
                message: "the access token is empty".to_owned(),
            });
        }
        install_ring_provider();

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| RemoteError::Request {
                action: "start the Google Drive runtime",
                path: root.to_owned(),
                message: error.to_string(),
            })?;
        let client = runtime
            .block_on(async {
                reqwest::Client::builder()
                    .tls_backend_rustls()
                    .connect_timeout(Duration::from_secs(10))
                    .timeout(Duration::from_secs(60))
                    .build()
            })
            .map_err(|error| RemoteError::Request {
                action: "build the Google Drive HTTP client",
                path: root.to_owned(),
                message: error.to_string(),
            })?;
        let transport = HttpTransporter::new(ReqwestTransport::new(client));
        let context = OperationContext::new().with_http_transport(transport);

        let mut builder = Gdrive::default().access_token(access_token);
        if !root.is_empty() {
            builder = builder.root(root);
        }
        let operator = Operator::new(builder)
            .map(|operator| operator.with_context(context))
            .map_err(|error| RemoteError::Request {
                action: "configure the Google Drive operator",
                path: root.to_owned(),
                message: error.to_string(),
            })?;

        Ok(Self { runtime, operator })
    }

    /// Check the version guard immediately before a write or delete.
    ///
    /// shortcut: Google Drive v3 has no ETag and OpenDAL has no conditional write, so
    /// this check and the write are two requests; upgrade when Drive or OpenDAL offers
    /// an atomic If-Match precondition.
    fn guard(&self, path: &str, condition: WriteCondition<'_>) -> Result<(), RemoteError> {
        match (condition, self.stat(path)?) {
            (WriteCondition::CreateOnly, Some(_)) => {
                Err(RemoteError::ConditionFailed(path.to_owned()))
            }
            (WriteCondition::CreateOnly, None) => Ok(()),
            (WriteCondition::IfMatch(etag), Some(meta)) if meta.etag == etag => Ok(()),
            (WriteCondition::IfMatch(_), Some(_)) => {
                Err(RemoteError::ConditionFailed(path.to_owned()))
            }
            (WriteCondition::IfMatch(_), None) => Err(RemoteError::NotFound(path.to_owned())),
        }
    }
}

impl RemoteStore for GdriveStore {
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
            // One odd name must not fail the whole listing; sync validates each
            // path and reports the ones it cannot use.
            let path = entry.path().to_owned();
            result.push(RemoteEntry {
                path,
                size: entry.metadata().content_length(),
                etag: etag(entry.metadata()),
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
            .block_on(self.operator.read(path))
            .map_err(|error| map_error("read remote file", path, error))?
            .to_vec();
        // The download is by file id; confirm the visible version did not change.
        match self.stat(path)? {
            Some(current) if current.etag == meta.etag => {}
            Some(_) => return Err(RemoteError::ConditionFailed(path.to_owned())),
            None => return Err(RemoteError::NotFound(path.to_owned())),
        }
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
        self.guard(path, condition)?;
        self.runtime
            .block_on(self.operator.write(path, bytes.to_vec()))
            .map_err(|error| map_error("write remote file", path, error))?;
        self.stat(path)?.ok_or_else(|| RemoteError::Request {
            action: "stat the remote file after writing",
            path: path.to_owned(),
            message: "the file is missing after a successful write".to_owned(),
        })
    }

    fn delete(&self, path: &str, if_match: &str) -> Result<(), RemoteError> {
        validate_path(path)?;
        self.guard(path, WriteCondition::IfMatch(if_match))?;
        self.runtime
            .block_on(self.operator.delete(path))
            .map_err(|error| map_error("delete remote file", path, error))
    }
}

/// Google Drive's only stable visible version is its modification time.
fn etag(metadata: &Metadata) -> Option<String> {
    metadata.last_modified().map(|time| time.to_string())
}

fn meta_from(path: &str, metadata: &Metadata) -> Result<RemoteMeta, RemoteError> {
    let etag = etag(metadata).ok_or_else(|| RemoteError::Unsupported {
        operation: "ETag (Google Drive modifiedTime)",
        path: path.to_owned(),
    })?;
    Ok(RemoteMeta {
        path: path.to_owned(),
        size: metadata.content_length(),
        etag,
    })
}

#[cfg(test)]
mod tests {
    use opendal_core::MetadataBuilder;

    use super::*;

    #[test]
    fn the_store_builds_without_connecting_and_keeps_the_token_private() {
        let token = "super-secret-token";
        let store = GdriveStore::open("notes", token).expect("store builds without connecting");
        let debug = format!("{store:?}");
        assert!(!debug.contains(token), "{debug}");
        assert!(!debug.contains("notes"), "{debug}");
    }

    #[test]
    fn roots_stay_relative_and_inside_the_drive_folder() {
        for root in ["", "sic", "sic/vault", "notes/2026"] {
            assert!(validate_root(root).is_ok(), "{root:?}");
        }
        for root in ["/sic", "sic/", "sic//vault", "sic/../vault", "sic\\vault"] {
            assert!(validate_root(root).is_err(), "{root:?}");
        }
    }

    #[test]
    fn an_empty_token_is_rejected_before_any_request() {
        assert!(GdriveStore::open("notes", " ").is_err());
    }

    #[test]
    fn metadata_without_a_modified_time_has_no_version() {
        let metadata = MetadataBuilder::file(0).build();
        assert_eq!(etag(&metadata), None);
        assert!(matches!(
            meta_from("a.md", &metadata),
            Err(RemoteError::Unsupported { .. })
        ));
    }
}
