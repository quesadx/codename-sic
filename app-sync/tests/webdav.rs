//! Real WebDAV round trip. Run with the keyring secret (`ksic secret set webdav`) or
//! the `KSIC_WEBDAV_*` variables set:
//!
//! ```text
//! KSIC_WEBDAV_URL=http://127.0.0.1:8080/remote.php/dav/files/admin \
//! KSIC_WEBDAV_ROOT=sic-test KSIC_WEBDAV_USERNAME=admin KSIC_WEBDAV_PASSWORD=secret \
//!   cargo test -p app-sync -- --ignored
//! ```
// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]

use app_sync::secrets::{self, SecretKind};
use app_sync::{RemoteStore, WebDavStore, WriteCondition};

#[test]
#[ignore = "needs a real WebDAV server in KSIC_WEBDAV_URL"]
fn webdav_round_trips_and_refuses_stale_writes() {
    let endpoint = std::env::var("KSIC_WEBDAV_URL").expect("KSIC_WEBDAV_URL");
    let root = std::env::var("KSIC_WEBDAV_ROOT").expect("KSIC_WEBDAV_ROOT");
    let username = std::env::var("KSIC_WEBDAV_USERNAME").ok();
    let password = secrets::resolve(SecretKind::WebDav).expect("resolve webdav secret");
    let store = WebDavStore::open(
        &endpoint,
        &root,
        username.as_deref(),
        password.as_ref().map(|secret| secret.expose()),
    )
    .expect("store opens");
    store.check().expect("endpoint and credentials work");

    let path = format!("app-sync-test-{}.md", std::process::id());
    let first = b"# first\n";
    let second = b"# second\n";
    let created = store
        .write(&path, first, WriteCondition::CreateOnly)
        .expect("create-only write");
    assert!(!created.etag.is_empty());
    eprintln!("webdav path: {path}");
    eprintln!("created etag: {}", created.etag);

    let read = store.read(&path).expect("read");
    assert_eq!(read.bytes, first);
    assert_eq!(read.etag, created.etag);

    let condition = WriteCondition::CreateOnly;
    assert!(
        matches!(
            store.write(&path, b"other", condition),
            Err(app_sync::RemoteError::ConditionFailed(_))
        ),
        "create-only must not overwrite"
    );

    let updated = store
        .write(&path, second, WriteCondition::IfMatch(&created.etag))
        .expect("if-match update");
    assert_ne!(updated.etag, created.etag);
    eprintln!("updated etag: {}", updated.etag);
    assert_eq!(store.read(&path).expect("read updated").bytes, second);

    assert!(
        matches!(
            store.write(&path, b"stale", WriteCondition::IfMatch(&created.etag)),
            Err(app_sync::RemoteError::ConditionFailed(_))
        ),
        "stale etag must be refused"
    );
    assert_eq!(
        store.read(&path).expect("read after stale write").bytes,
        second
    );

    assert!(
        matches!(
            store.delete(&path, &created.etag),
            Err(app_sync::RemoteError::ConditionFailed(_))
        ),
        "stale delete must be refused"
    );
    assert!(
        store
            .stat(&path)
            .expect("stat after stale delete")
            .is_some()
    );

    store.delete(&path, &updated.etag).expect("delete");
    assert_eq!(store.stat(&path).expect("stat after delete"), None);
    eprintln!("stale create, update and delete refused; file deleted");
    assert!(
        store
            .list()
            .expect("list")
            .iter()
            .all(|entry| entry.path != path)
    );
}
