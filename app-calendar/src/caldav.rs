//! Two-way CalDAV sync for one vdir collection.
//!
//! Remote resources are paired with local files by resource name (the last href segment)
//! or, on a first sync, by UID. A state file records each href's ETag and the local blake3
//! hash, so an edit can be attributed to one side. Every remote write is conditional on
//! an ETag, and a both-sides edit copies the local resource into `conflicts/` before the
//! remote version is pulled. The state is rebuildable: a missing or invalid file only
//! forces a full reconcile and never deletes from an unknown baseline.
// Desktop-only module (dormant CalDAV, file watcher, log files): D-0058 web limits
// do not apply.
#![allow(clippy::disallowed_methods)]

use app_core::fs;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use blake3::Hash;
use http::header::AUTHORIZATION;
use http::{HeaderValue, Request, Response, Uri};
use hyper::body::Incoming;
use hyper_rustls::HttpsConnectorBuilder;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use libdav::caldav::{FindCalendarHomeSet, FindCalendars, GetCalendarResources};
use libdav::dav::{Delete, FoundCollection, GetEtag, PutResource, WebDavClient};
use libdav::encoding::{normalise_percent_encoded, strict_percent_encoded};
use libdav::names;
use serde::{Deserialize, Serialize};
use tower_service::Service;

use crate::store::{atomic_create, valid_name};
use crate::{CalendarFile, CalendarStore, StoreError};

const STATE_FILE: &str = ".caldav.json";
const CONFLICT_DIR: &str = "conflicts";
const CONTENT_TYPE: &str = "text/calendar";

/// Where and how to reach one CalDAV collection.
///
/// `server` is the scheme, host and port only; the request paths come from `calendar`.
/// There is deliberately no password field: callers pass it to [`sync`] separately so it
/// can come from the environment or a keyring instead of a config file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalDavConfig {
    pub server: String,
    /// Absolute path of the collection on the server, e.g. `/user/calendar/`. Empty means
    /// discover the server's calendars and use the only one.
    pub calendar: String,
    pub username: Option<String>,
}

/// One calendar returned by [`discover`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarCollection {
    /// Absolute path of the collection, ending with `/`.
    pub href: String,
    /// Display name, or the last path segment when the server has no display name.
    pub name: String,
}

/// What one sync changed. Warnings do not stop the remaining resources.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub pulled: usize,
    pub pushed: usize,
    pub deleted_local: usize,
    pub deleted_remote: usize,
    pub conflicts: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("invalid CalDAV server URL: {0:?}")]
    InvalidServer(String),
    #[error("invalid CalDAV calendar path: {0:?}")]
    InvalidCalendar(String),
    #[error("CalDAV discovery failed: {0}")]
    Discovery(String),
    #[error("cannot start the CalDAV runtime: {0}")]
    Runtime(String),
    #[error("CalDAV request failed while trying to {action} {href}: {message}")]
    Remote {
        action: &'static str,
        href: String,
        message: String,
    },
    #[error("cannot write a conflict copy for {name:?}: {source}")]
    ConflictCopy {
        name: String,
        #[source]
        source: io::Error,
    },
    #[error("cannot read sync state {path}: {source}")]
    StateRead {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cannot write sync state {path}: {source}")]
    StateWrite {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Sync one local collection with one remote collection.
///
/// When `config.calendar` is empty, the server's calendars are discovered first. Zero or
/// several calendars fail with the available names; one is used. The future is driven on
/// a private tokio runtime because `libdav` is async while the rest of the app is not.
/// Callers on the UI thread should run this off the main thread.
pub fn sync(
    store: &CalendarStore,
    config: &CalDavConfig,
    password: Option<&str>,
) -> Result<SyncReport, SyncError> {
    runtime()?.block_on(async {
        let config = resolve_calendar(config, password).await?;
        let mut remote = DavRemote::new(&config, password)?;
        let calendar = remote.calendar.clone();
        let collection = format!("{} {calendar}", config.server);
        sync_with(store, &mut remote, &calendar, &collection).await
    })
}

/// Discover the calendars the server offers to this user.
///
/// This follows `/.well-known/caldav`, then asks for the current-user principal and its
/// calendar home set. A `server` that already contains a path skips the well-known step
/// and is used as the DAV context path.
pub fn discover(
    server: &str,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<Vec<CalendarCollection>, SyncError> {
    runtime()?.block_on(discover_with(server, username, password))
}

fn runtime() -> Result<tokio::runtime::Runtime, SyncError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| SyncError::Runtime(error.to_string()))
}

async fn resolve_calendar(
    config: &CalDavConfig,
    password: Option<&str>,
) -> Result<CalDavConfig, SyncError> {
    if !config.calendar.is_empty() {
        return Ok(config.clone());
    }
    let calendars = discover_with(&config.server, config.username.as_deref(), password).await?;
    Ok(CalDavConfig {
        calendar: pick_calendar(&calendars)?,
        ..config.clone()
    })
}

fn pick_calendar(calendars: &[CalendarCollection]) -> Result<String, SyncError> {
    match calendars {
        [] => Err(SyncError::Discovery(
            "the server reports no calendars".to_string(),
        )),
        [calendar] => Ok(calendar.href.clone()),
        many => Err(SyncError::Discovery(format!(
            "the server reports {} calendars ({}); set caldav.calendar to one of them",
            many.len(),
            many.iter()
                .map(|calendar| calendar.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

async fn discover_with(
    server: &str,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<Vec<CalendarCollection>, SyncError> {
    let mut base = parse_server(server)?;
    let service = libdav::caldav::service_for_url(&base)
        .map_err(|_| SyncError::InvalidServer(server.to_string()))?;
    let mut client = client_at(base.clone(), username, password)?;
    if base.path() == "/" || base.path().is_empty() {
        let host = base.host().unwrap_or_default().to_string();
        let port = base.port_u16().unwrap_or_else(|| service.default_port());
        match client.find_context_path(service, &host, port).await {
            Ok(Some(context)) => {
                base = context;
                client = client_at(base.clone(), username, password)?;
            }
            Ok(None) => {}
            Err(error) => {
                return Err(SyncError::Discovery(format!(
                    "cannot resolve the CalDAV context path on {base}: {error}"
                )));
            }
        }
    }

    let principal = client
        .find_current_user_principal()
        .await
        .map_err(|error| {
            SyncError::Discovery(format!(
                "cannot resolve the user principal on {base}: {error}"
            ))
        })?
        .ok_or_else(|| SyncError::Discovery(format!("{base} reports no current-user-principal")))?;
    let home = client
        .request(FindCalendarHomeSet::new(principal.path()))
        .await
        .map_err(|error| {
            SyncError::Discovery(format!(
                "cannot resolve the calendar home set for {principal}: {error}"
            ))
        })?
        .home_sets
        .into_iter()
        .next()
        .ok_or_else(|| SyncError::Discovery(format!("{principal} reports no calendar home set")))?;
    let mut calendars = client
        .request(FindCalendars::new(home.path()))
        .await
        .map_err(|error| {
            SyncError::Discovery(format!("cannot list the calendars in {home}: {error}"))
        })?
        .calendars
        .into_iter()
        .map(calendar_collection)
        .collect::<Vec<_>>();
    calendars.sort_by(|a, b| a.href.cmp(&b.href));
    calendars.dedup_by(|a, b| a.href == b.href);
    calendars.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.href.cmp(&b.href)));
    Ok(calendars)
}

fn calendar_collection(found: FoundCollection) -> CalendarCollection {
    let mut href = found.href;
    if !href.ends_with('/') {
        href.push('/');
    }
    let name = found
        .properties
        .into_iter()
        .find(|(property, _)| property.name() == names::DISPLAY_NAME.name())
        .and_then(|(_, value)| value)
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| {
            let trimmed = href.trim_end_matches('/');
            trimmed.rsplit('/').next().unwrap_or(trimmed).to_string()
        });
    CalendarCollection { href, name }
}

/// One remote resource fetched in the initial `calendar-query`.
struct RemoteResource {
    href: String,
    etag: String,
    calendar: CalendarFile,
}

struct RemoteFetch {
    resources: Vec<RemoteResource>,
    /// Hrefs whose body or metadata could not be fetched. Absence from `resources` for
    /// one of these is not a remote deletion.
    failed: BTreeSet<String>,
    warnings: Vec<String>,
}

/// The protocol operations the sync planner needs. Tests replace this with a map.
trait Remote {
    async fn fetch(&mut self) -> Result<RemoteFetch, SyncError>;
    async fn create(&mut self, href: &str, data: &str) -> Result<String, SyncError>;
    async fn update(&mut self, href: &str, data: &str, etag: &str) -> Result<String, SyncError>;
    async fn delete(&mut self, href: &str, etag: &str) -> Result<(), SyncError>;
}

/// A WebDAV client that adds one optional basic-auth header.
#[derive(Clone)]
struct BasicAuth<S> {
    inner: S,
    authorization: Option<HeaderValue>,
}

impl<S> Service<Request<String>> for BasicAuth<S>
where
    S: Service<Request<String>, Response = Response<Incoming>>,
{
    type Response = Response<Incoming>;
    type Error = S::Error;
    type Future = S::Future;

    fn poll_ready(
        &mut self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, mut request: Request<String>) -> Self::Future {
        if let Some(authorization) = &self.authorization {
            request
                .headers_mut()
                .insert(AUTHORIZATION, authorization.clone());
        }
        self.inner.call(request)
    }
}

type HttpClient = BasicAuth<Client<hyper_rustls::HttpsConnector<HttpConnector>, String>>;

struct DavRemote {
    client: WebDavClient<HttpClient>,
    calendar: String,
}

impl DavRemote {
    fn new(config: &CalDavConfig, password: Option<&str>) -> Result<Self, SyncError> {
        let server = parse_server(&config.server)?;
        if !config.calendar.starts_with('/') || config.calendar.chars().any(char::is_whitespace) {
            return Err(SyncError::InvalidCalendar(config.calendar.clone()));
        }
        let mut calendar = config.calendar.clone();
        if !calendar.ends_with('/') {
            calendar.push('/');
        }
        Ok(Self {
            client: client_at(server, config.username.as_deref(), password)?,
            calendar,
        })
    }
}

fn parse_server(server: &str) -> Result<Uri, SyncError> {
    let invalid = || SyncError::InvalidServer(redact_userinfo(server));
    let uri = Uri::try_from(server).map_err(|_| invalid())?;
    // Credentials belong in the keyring, never in a URL that error messages echo.
    if !matches!(uri.scheme_str(), Some("http" | "https"))
        || uri.authority().is_none()
        || uri
            .authority()
            .is_some_and(|authority| authority.as_str().contains('@'))
        || uri.query().is_some()
        || server.contains('#')
    {
        return Err(invalid());
    }
    Ok(uri)
}

/// Keep `user:password@` out of a rejected URL that may be shown or logged.
fn redact_userinfo(server: &str) -> String {
    let Some((scheme, rest)) = server.split_once("://") else {
        return server.to_owned();
    };
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let Some((_, host)) = authority.rsplit_once('@') else {
        return server.to_owned();
    };
    let mut redacted = format!("{scheme}://<redacted>@{host}");
    if !path.is_empty() {
        redacted.push('/');
        redacted.push_str(path);
    }
    redacted
}

fn client_at(
    base: Uri,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<WebDavClient<HttpClient>, SyncError> {
    let authorization = match username {
        Some(username) => {
            let credentials = STANDARD.encode(format!("{username}:{}", password.unwrap_or("")));
            let mut value = HeaderValue::from_str(&format!("Basic {credentials}"))
                .map_err(|_| SyncError::InvalidServer(base.to_string()))?;
            value.set_sensitive(true);
            Some(value)
        }
        None => None,
    };

    let connector = HttpsConnectorBuilder::new()
        .with_provider_and_native_roots(rustls::crypto::ring::default_provider())
        .map_err(|error| SyncError::Runtime(format!("TLS setup failed: {error}")))?
        .https_or_http()
        .enable_http1()
        .build();
    let inner = Client::builder(TokioExecutor::new()).build(connector);
    Ok(WebDavClient::new(
        base,
        BasicAuth {
            inner,
            authorization,
        },
    ))
}

impl Remote for DavRemote {
    async fn fetch(&mut self) -> Result<RemoteFetch, SyncError> {
        let response = self
            .client
            .request(GetCalendarResources::new(&self.calendar))
            .await
            .map_err(|error| SyncError::Remote {
                action: "fetch the collection",
                href: self.calendar.clone(),
                message: error.to_string(),
            })?;
        let mut resources = Vec::new();
        let mut failed = BTreeSet::new();
        let mut warnings = Vec::new();
        for resource in response.resources {
            match resource.content {
                Ok(content) => match CalendarFile::parse(&content.data) {
                    Ok(calendar) => resources.push(RemoteResource {
                        href: resource.href,
                        etag: content.etag,
                        calendar,
                    }),
                    Err(error) => {
                        warnings.push(format!("{}: {error}", resource.href));
                        failed.insert(resource.href);
                    }
                },
                Err(status) => {
                    warnings.push(format!("{}: server returned {status}", resource.href));
                    failed.insert(resource.href);
                }
            }
        }
        Ok(RemoteFetch {
            resources,
            failed,
            warnings,
        })
    }

    async fn create(&mut self, href: &str, data: &str) -> Result<String, SyncError> {
        let response = self
            .client
            .request(PutResource::new(href).create(data, CONTENT_TYPE))
            .await
            .map_err(|error| SyncError::Remote {
                action: "create",
                href: href.to_string(),
                message: error.to_string(),
            })?;
        match response.etag {
            Some(etag) => Ok(etag),
            None => self.etag(href).await,
        }
    }

    async fn update(&mut self, href: &str, data: &str, etag: &str) -> Result<String, SyncError> {
        let response = self
            .client
            .request(PutResource::new(href).update(data, CONTENT_TYPE, etag))
            .await
            .map_err(|error| SyncError::Remote {
                action: "update",
                href: href.to_string(),
                message: error.to_string(),
            })?;
        match response.etag {
            Some(etag) => Ok(etag),
            None => self.etag(href).await,
        }
    }

    async fn delete(&mut self, href: &str, etag: &str) -> Result<(), SyncError> {
        self.client
            .request(Delete::new(href).with_etag(etag))
            .await
            .map(|_| ())
            .map_err(|error| SyncError::Remote {
                action: "delete",
                href: href.to_string(),
                message: error.to_string(),
            })
    }
}

impl DavRemote {
    async fn etag(&mut self, href: &str) -> Result<String, SyncError> {
        self.client
            .request(GetEtag::new(href))
            .await
            .map(|response| response.etag)
            .map_err(|error| SyncError::Remote {
                action: "read the ETag of",
                href: href.to_string(),
                message: error.to_string(),
            })
    }
}

#[derive(Serialize, Deserialize, Default)]
struct SyncState {
    /// The server and collection path this state belongs to. A changed config starts a
    /// fresh reconcile instead of deleting files against an unrelated baseline.
    #[serde(default)]
    collection: String,
    #[serde(default)]
    entries: BTreeMap<String, StateEntry>,
}

#[derive(Clone, Serialize, Deserialize)]
struct StateEntry {
    local: String,
    etag: String,
    hash: String,
}

struct LocalFile {
    calendar: CalendarFile,
    hash: Hash,
}

struct LocalSnapshot {
    files: BTreeMap<String, LocalFile>,
    broken: BTreeSet<String>,
}

impl LocalSnapshot {
    fn read(store: &CalendarStore) -> Result<(Self, Vec<String>), SyncError> {
        let mut files = BTreeMap::new();
        let mut broken = BTreeSet::new();
        let mut warnings = Vec::new();
        for name in store.list_calendars()? {
            match store.read_calendar(&name) {
                Ok(stored) => {
                    files.insert(
                        name,
                        LocalFile {
                            calendar: stored.calendar,
                            hash: stored.hash,
                        },
                    );
                }
                Err(error) => {
                    warnings.push(format!("{name}: {error}"));
                    broken.insert(name);
                }
            }
        }
        Ok((Self { files, broken }, warnings))
    }
}

async fn sync_with<R: Remote>(
    store: &CalendarStore,
    remote: &mut R,
    calendar: &str,
    collection: &str,
) -> Result<SyncReport, SyncError> {
    let (local, mut warnings) = LocalSnapshot::read(store)?;
    let state_path = store.root().join(STATE_FILE);
    let mut state = load_state(&state_path, &mut warnings)?;
    if !state.collection.is_empty() && state.collection != collection {
        warnings
            .push("sync state belongs to another collection; reconciling from scratch".to_string());
        state = SyncState::default();
    }
    state.collection = collection.to_string();
    let mut report = SyncReport::default();

    let fetched = remote.fetch().await?;
    warnings.extend(fetched.warnings);
    let failed = fetched.failed;
    let mut remote_by_href = BTreeMap::new();
    for resource in fetched.resources {
        remote_by_href.insert(resource.href.clone(), resource);
    }

    // A remote href can be paired by name, or on a first sync by UID.
    let mut remote_by_name = BTreeMap::new();
    let mut remote_by_uid: BTreeMap<String, String> = BTreeMap::new();
    let mut ambiguous_names = BTreeSet::new();
    let mut ambiguous_uids = BTreeSet::new();
    for (href, resource) in &remote_by_href {
        if let Some(name) = href_name(href)
            && remote_by_name.insert(name.clone(), href.clone()).is_some()
        {
            ambiguous_names.insert(name);
        }
        if let Some(uid) = first_uid(&resource.calendar)
            && remote_by_uid.insert(uid.clone(), href.clone()).is_some()
        {
            ambiguous_uids.insert(uid);
        }
    }
    for name in ambiguous_names {
        remote_by_name.remove(&name);
        warnings.push(format!(
            "remote resources share the name {name:?}; pairing by name skipped"
        ));
    }
    for uid in ambiguous_uids {
        remote_by_uid.remove(&uid);
    }

    let mut seen_hrefs: BTreeSet<String> = state.entries.keys().cloned().collect();
    let mut used_names: HashSet<String> = local.files.keys().cloned().collect();
    let mut tracked_locals: BTreeSet<String> = state
        .entries
        .values()
        .map(|entry| entry.local.clone())
        .collect();

    let state_hrefs: Vec<String> = state.entries.keys().cloned().collect();
    for href in state_hrefs {
        let Some(entry) = state.entries.get(&href).cloned() else {
            continue;
        };
        let local_file = local.files.get(&entry.local);
        let remote_file = remote_by_href.get(&href);
        if local_file.is_none() && local.broken.contains(&entry.local) {
            warnings.push(format!(
                "{}: unreadable local resource; left untouched",
                entry.local
            ));
            continue;
        }
        if failed.contains(&href) {
            warnings.push(format!(
                "{}: remote resource could not be read; left untouched",
                entry.local
            ));
            continue;
        }

        match (local_file, remote_file) {
            (None, None) => {
                state.entries.remove(&href);
            }
            (None, Some(remote_file)) => {
                if remote_file.etag == entry.etag {
                    match remote.delete(&href, &remote_file.etag).await {
                        Ok(()) => {
                            state.entries.remove(&href);
                            report.deleted_remote += 1;
                            // The fetched maps still hold the deleted resource; without
                            // this, a renamed local file can re-pair with the dead href.
                            remote_by_href.remove(&href);
                            remote_by_name.retain(|_, mapped| mapped != &href);
                            remote_by_uid.retain(|_, mapped| mapped != &href);
                            seen_hrefs.remove(&href);
                        }
                        Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                    }
                } else {
                    warnings.push(format!(
                        "{}: local file was deleted but the remote changed; pulling remote",
                        entry.local
                    ));
                    match pull_into_existing(store, &entry.local, remote_file, None).await {
                        Ok(hash) => {
                            report.pulled += 1;
                            state.entries.insert(
                                href.clone(),
                                StateEntry {
                                    local: entry.local.clone(),
                                    etag: remote_file.etag.clone(),
                                    hash: hash_string(&hash),
                                },
                            );
                        }
                        Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                    }
                }
            }
            (Some(local_file), None) => {
                if hash_string(&local_file.hash) == entry.hash {
                    match store.delete_calendar(&entry.local, &local_file.hash) {
                        Ok(()) => {
                            state.entries.remove(&href);
                            used_names.remove(&entry.local);
                            report.deleted_local += 1;
                        }
                        Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                    }
                } else {
                    let data = local_file.calendar.to_ical();
                    match remote.create(&href, &data).await {
                        Ok(etag) => {
                            remember_pairing(
                                &mut remote_by_name,
                                &mut remote_by_uid,
                                &href,
                                &local_file.calendar,
                            );
                            state.entries.insert(
                                href.clone(),
                                StateEntry {
                                    local: entry.local.clone(),
                                    etag,
                                    hash: hash_string(&local_file.hash),
                                },
                            );
                            report.pushed += 1;
                        }
                        Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                    }
                }
            }
            (Some(local_file), Some(remote_file)) => {
                let local_changed = hash_string(&local_file.hash) != entry.hash;
                let remote_changed = remote_file.etag != entry.etag;
                match (local_changed, remote_changed) {
                    (false, false) => {}
                    (false, true) => {
                        match pull_into_existing(
                            store,
                            &entry.local,
                            remote_file,
                            Some(&local_file.hash),
                        )
                        .await
                        {
                            Ok(hash) => {
                                report.pulled += 1;
                                state.entries.insert(
                                    href.clone(),
                                    StateEntry {
                                        local: entry.local.clone(),
                                        etag: remote_file.etag.clone(),
                                        hash: hash_string(&hash),
                                    },
                                );
                            }
                            Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                        }
                    }
                    (true, false) => {
                        let data = local_file.calendar.to_ical();
                        match remote.update(&href, &data, &remote_file.etag).await {
                            Ok(etag) => {
                                state.entries.insert(
                                    href.clone(),
                                    StateEntry {
                                        local: entry.local.clone(),
                                        etag,
                                        hash: hash_string(&local_file.hash),
                                    },
                                );
                                report.pushed += 1;
                            }
                            Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                        }
                    }
                    (true, true) => match conflict_copy(store, &entry.local) {
                        Ok(path) => {
                            warnings.push(format!(
                                "{}: kept local copy at {}",
                                entry.local,
                                path.display()
                            ));
                            match pull_into_existing(
                                store,
                                &entry.local,
                                remote_file,
                                Some(&local_file.hash),
                            )
                            .await
                            {
                                Ok(hash) => {
                                    report.conflicts += 1;
                                    report.pulled += 1;
                                    state.entries.insert(
                                        href.clone(),
                                        StateEntry {
                                            local: entry.local.clone(),
                                            etag: remote_file.etag.clone(),
                                            hash: hash_string(&hash),
                                        },
                                    );
                                }
                                Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                            }
                        }
                        Err(error) => warnings.push(format!("{}: {error}", entry.local)),
                    },
                }
            }
        }
    }

    // Local resources with no state row: pair by name or UID, else upload.
    let untracked: Vec<String> = local
        .files
        .keys()
        .filter(|name| !tracked_locals.contains(*name))
        .cloned()
        .collect();
    for name in untracked {
        let Some(local_file) = local.files.get(&name) else {
            continue;
        };
        let uid = first_uid(&local_file.calendar);
        let href = remote_by_name
            .get(&name)
            .filter(|href| !state.entries.contains_key(*href))
            .cloned()
            .or_else(|| {
                uid.as_ref()
                    .and_then(|uid| remote_by_uid.get(uid))
                    .filter(|href| !state.entries.contains_key(*href))
                    .cloned()
            });
        if href.is_none()
            && let Some(uid) = &uid
            && let Some(tracked) = remote_by_uid.get(uid)
            && state.entries.contains_key(tracked)
        {
            warnings.push(format!(
                "{name}: UID {uid:?} already belongs to {tracked}; not uploaded"
            ));
            tracked_locals.insert(name.clone());
            continue;
        }
        if let Some(href) = href {
            let Some(remote_file) = remote_by_href.get(&href) else {
                continue;
            };
            if remote_file.calendar.to_ical() == local_file.calendar.to_ical() {
                state.entries.insert(
                    href.clone(),
                    StateEntry {
                        local: name.clone(),
                        etag: remote_file.etag.clone(),
                        hash: hash_string(&local_file.hash),
                    },
                );
            } else {
                match conflict_copy(store, &name) {
                    Ok(path) => {
                        warnings.push(format!("{name}: kept local copy at {}", path.display()));
                        match pull_into_existing(store, &name, remote_file, Some(&local_file.hash))
                            .await
                        {
                            Ok(hash) => {
                                report.conflicts += 1;
                                report.pulled += 1;
                                state.entries.insert(
                                    href.clone(),
                                    StateEntry {
                                        local: name.clone(),
                                        etag: remote_file.etag.clone(),
                                        hash: hash_string(&hash),
                                    },
                                );
                            }
                            Err(error) => warnings.push(format!("{name}: {error}")),
                        }
                    }
                    Err(error) => warnings.push(format!("{name}: {error}")),
                }
            }
            seen_hrefs.insert(href);
            tracked_locals.insert(name.clone());
            continue;
        }

        let href = match href_for(calendar, &name) {
            Ok(href) => href,
            Err(message) => {
                warnings.push(format!("{name}: {message}"));
                continue;
            }
        };
        let data = local_file.calendar.to_ical();
        match remote.create(&href, &data).await {
            Ok(etag) => {
                remember_pairing(
                    &mut remote_by_name,
                    &mut remote_by_uid,
                    &href,
                    &local_file.calendar,
                );
                state.entries.insert(
                    href.clone(),
                    StateEntry {
                        local: name.clone(),
                        etag,
                        hash: hash_string(&local_file.hash),
                    },
                );
                report.pushed += 1;
                seen_hrefs.insert(href);
            }
            Err(error) => warnings.push(format!("{name}: {error}")),
        }
        tracked_locals.insert(name);
    }

    // Remote resources with no state row: pull them under a free local name.
    for (href, remote_file) in &remote_by_href {
        if seen_hrefs.contains(href) || state.entries.contains_key(href) {
            continue;
        }
        let base = href_name(href).or_else(|| {
            first_uid(&remote_file.calendar).map(|uid| {
                let mut scratch = HashSet::new();
                crate::transfer::resource_name(&uid, &mut scratch)
            })
        });
        let Some(base) = base else {
            warnings.push(format!("{href}: no usable local name"));
            continue;
        };
        let name = unique_name(&base, &mut used_names);
        match store.create_calendar(&name, &remote_file.calendar) {
            Ok(hash) => {
                used_names.insert(name.clone());
                state.entries.insert(
                    href.clone(),
                    StateEntry {
                        local: name.clone(),
                        etag: remote_file.etag.clone(),
                        hash: hash_string(&hash),
                    },
                );
                report.pulled += 1;
            }
            Err(error) => warnings.push(format!("{href}: {error}")),
        }
    }

    write_state(&state_path, &state)?;
    report.warnings = warnings;
    Ok(report)
}

async fn pull_into_existing(
    store: &CalendarStore,
    name: &str,
    remote: &RemoteResource,
    expected: Option<&Hash>,
) -> Result<Hash, SyncError> {
    let result = match expected {
        Some(hash) => store.update_calendar(name, &remote.calendar, hash),
        None => store.create_calendar(name, &remote.calendar),
    };
    result.map_err(SyncError::Store)
}

fn load_state(path: &Path, warnings: &mut Vec<String>) -> Result<SyncState, SyncError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(SyncState::default()),
        Err(source) => {
            return Err(SyncError::StateRead {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    match serde_json::from_str(&text) {
        Ok(state) => Ok(state),
        Err(error) => {
            warnings.push(format!(
                "{}: unreadable sync state ({error}); reconciling from scratch",
                path.display()
            ));
            Ok(SyncState::default())
        }
    }
}

fn write_state(path: &Path, state: &SyncState) -> Result<(), SyncError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let text = serde_json::to_vec_pretty(state)
        .map_err(|error| SyncError::Runtime(format!("cannot serialize sync state: {error}")))?;
    let mut attempt = 0u32;
    let temp = loop {
        let candidate = parent.join(format!(
            ".{STATE_FILE}.{}.{attempt}.tmp",
            std::process::id()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                if let Err(source) = file.write_all(&text).and_then(|()| file.sync_all()) {
                    let _ = fs::remove_file(&candidate);
                    return Err(SyncError::StateWrite {
                        path: path.to_path_buf(),
                        source,
                    });
                }
                break candidate;
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && attempt < 100 => {
                attempt += 1;
            }
            Err(source) => {
                return Err(SyncError::StateWrite {
                    path: path.to_path_buf(),
                    source,
                });
            }
        }
    };
    if let Err(source) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        return Err(SyncError::StateWrite {
            path: path.to_path_buf(),
            source,
        });
    }
    Ok(())
}

fn conflict_copy(store: &CalendarStore, name: &str) -> Result<PathBuf, SyncError> {
    let dir = store.root().join(CONFLICT_DIR);
    fs::create_dir_all(&dir).map_err(|source| SyncError::ConflictCopy {
        name: name.to_string(),
        source,
    })?;
    let bytes = fs::read(store.root().join(name)).map_err(|source| SyncError::ConflictCopy {
        name: name.to_string(),
        source,
    })?;
    let stamp = jiff::Timestamp::now().as_second();
    for attempt in 0..100 {
        let path = dir.join(format!("{stamp}-{attempt}-{name}"));
        match atomic_create(&path, &bytes) {
            Ok(()) => return Ok(path),
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(source) => {
                return Err(SyncError::ConflictCopy {
                    name: name.to_string(),
                    source,
                });
            }
        }
    }
    Err(SyncError::ConflictCopy {
        name: name.to_string(),
        source: io::Error::new(io::ErrorKind::AlreadyExists, "too many conflict copies"),
    })
}

fn href_name(href: &str) -> Option<String> {
    let normalised = normalise_percent_encoded(href).ok()?;
    let name = normalised.rsplit('/').next()?;
    valid_name(name).then(|| name.to_string())
}

fn href_for(calendar: &str, name: &str) -> Result<String, String> {
    if calendar.is_empty() {
        return Err("no calendar path is configured".to_string());
    }
    let raw = format!("{calendar}{name}");
    let encoded = strict_percent_encoded(&raw);
    normalise_percent_encoded(&encoded)
        .map(Cow::into_owned)
        .map_err(|_| "resource name cannot be represented as a URL".to_string())
}

fn first_uid(calendar: &CalendarFile) -> Option<String> {
    calendar
        .events()
        .find_map(|event| event.ok())
        .map(|event| event.uid)
        .or_else(|| {
            calendar
                .todos()
                .find_map(|todo| todo.ok())
                .map(|todo| todo.uid)
        })
}

fn remember_pairing(
    by_name: &mut BTreeMap<String, String>,
    by_uid: &mut BTreeMap<String, String>,
    href: &str,
    calendar: &CalendarFile,
) {
    if let Some(name) = href_name(href) {
        by_name.insert(name, href.to_owned());
    }
    if let Some(uid) = first_uid(calendar) {
        by_uid.insert(uid, href.to_owned());
    }
}

fn unique_name(base: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let stem = base.strip_suffix(".ics").unwrap_or(base);
    let mut counter = 2;
    loop {
        let candidate = format!("{stem}-{counter}.ics");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        counter += 1;
    }
}

fn hash_string(hash: &Hash) -> String {
    hash.to_hex().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use tempfile::TempDir;

    const CALENDAR: &str = "/user/calendar/";

    fn event(uid: &str, summary: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nSUMMARY:{summary}\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n"
        )
    }

    #[derive(Default)]
    struct FakeRemote {
        resources: BTreeMap<String, (String, String)>,
        failed: BTreeSet<String>,
        etag: usize,
        reject_update: bool,
        reject_delete: bool,
    }

    impl FakeRemote {
        fn insert(&mut self, href: &str, data: String) {
            self.etag += 1;
            self.resources
                .insert(href.to_string(), (format!("\"{}\"", self.etag), data));
        }

        fn data(&self, href: &str) -> &str {
            &self.resources.get(href).expect("remote resource").1
        }

        fn conditional(&self, href: &str, etag: &str) -> bool {
            self.resources
                .get(href)
                .is_some_and(|(current, _)| current == etag)
        }
    }

    impl Remote for FakeRemote {
        async fn fetch(&mut self) -> Result<RemoteFetch, SyncError> {
            Ok(RemoteFetch {
                resources: self
                    .resources
                    .iter()
                    .map(|(href, (etag, data))| RemoteResource {
                        href: href.clone(),
                        etag: etag.clone(),
                        calendar: CalendarFile::parse(data).expect("fixture"),
                    })
                    .collect(),
                failed: self.failed.clone(),
                warnings: Vec::new(),
            })
        }

        async fn create(&mut self, href: &str, data: &str) -> Result<String, SyncError> {
            if self.resources.contains_key(href) {
                return Err(remote_error("create", href));
            }
            self.insert(href, data.to_string());
            Ok(self.resources[href].0.clone())
        }

        async fn update(
            &mut self,
            href: &str,
            data: &str,
            etag: &str,
        ) -> Result<String, SyncError> {
            if self.reject_update || !self.conditional(href, etag) {
                return Err(remote_error("update", href));
            }
            self.insert(href, data.to_string());
            Ok(self.resources[href].0.clone())
        }

        async fn delete(&mut self, href: &str, etag: &str) -> Result<(), SyncError> {
            if self.reject_delete || !self.conditional(href, etag) {
                return Err(remote_error("delete", href));
            }
            self.resources.remove(href);
            Ok(())
        }
    }

    fn remote_error(action: &'static str, href: &str) -> SyncError {
        SyncError::Remote {
            action,
            href: href.to_string(),
            message: "precondition failed".to_string(),
        }
    }

    fn store(dir: &TempDir) -> CalendarStore {
        CalendarStore::create(dir.path().join("calendar")).expect("store")
    }

    fn block_on<R: Remote>(store: &CalendarStore, remote: &mut R) -> Result<SyncReport, SyncError> {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime")
            .block_on(sync_with(store, remote, CALENDAR, CALENDAR))
    }

    fn local_summaries(store: &CalendarStore) -> Vec<String> {
        store
            .list_calendars()
            .expect("list")
            .into_iter()
            .map(|name| {
                let text = fs::read_to_string(store.root().join(name)).expect("read");
                CalendarFile::parse(&text).expect("parse").to_ical()
            })
            .collect()
    }

    #[test]
    fn pulls_new_remote_resources_and_records_state() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}a.ics"), event("a", "Remote A"));

        let report = block_on(&store, &mut remote).expect("sync");

        assert_eq!(report.pulled, 1);
        assert_eq!(report.pushed, 0);
        assert!(store.root().join("a.ics").is_file());
        assert!(store.root().join(STATE_FILE).is_file());
        assert!(local_summaries(&store)[0].contains("SUMMARY:Remote A"));
    }

    #[test]
    fn pushes_new_local_resources_and_then_noops() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let calendar = CalendarFile::parse(&event("b", "Local B")).expect("fixture");
        store.create_calendar("b.ics", &calendar).expect("local");
        let mut remote = FakeRemote::default();

        let report = block_on(&store, &mut remote).expect("first sync");
        assert_eq!(report.pushed, 1);
        assert!(
            remote
                .data(&format!("{CALENDAR}b.ics"))
                .contains("SUMMARY:Local B")
        );

        let report = block_on(&store, &mut remote).expect("second sync");
        assert_eq!(
            (
                report.pulled,
                report.pushed,
                report.deleted_local,
                report.deleted_remote
            ),
            (0, 0, 0, 0)
        );
    }

    #[test]
    fn attributes_changes_to_one_side() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}c.ics"), event("c", "First"));
        block_on(&store, &mut remote).expect("initial");

        remote.insert(&format!("{CALENDAR}c.ics"), event("c", "Remote edit"));
        block_on(&store, &mut remote).expect("pull");
        assert!(local_summaries(&store)[0].contains("SUMMARY:Remote edit"));

        let path = store.root().join("c.ics");
        let updated = event("c", "Local edit");
        fs::write(&path, &updated).expect("edit local");
        let report = block_on(&store, &mut remote).expect("push");
        assert_eq!(report.pushed, 1);
        assert!(
            remote
                .data(&format!("{CALENDAR}c.ics"))
                .contains("SUMMARY:Local edit")
        );
    }

    #[test]
    fn deletes_on_each_side_only_once() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}d.ics"), event("d", "Delete remote"));
        remote.insert(&format!("{CALENDAR}e.ics"), event("e", "Delete local"));
        block_on(&store, &mut remote).expect("initial");

        remote.resources.remove(&format!("{CALENDAR}d.ics"));
        let report = block_on(&store, &mut remote).expect("remote delete");
        assert_eq!(report.deleted_local, 1);
        assert!(!store.root().join("d.ics").exists());

        fs::remove_file(store.root().join("e.ics")).expect("delete local");
        let report = block_on(&store, &mut remote).expect("local delete");
        assert_eq!(report.deleted_remote, 1);
        assert!(!remote.resources.contains_key(&format!("{CALENDAR}e.ics")));
    }

    #[test]
    fn both_sides_edited_keeps_a_conflict_copy_then_pulls_remote() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}f.ics"), event("f", "Base"));
        block_on(&store, &mut remote).expect("initial");

        remote.insert(&format!("{CALENDAR}f.ics"), event("f", "Remote edit"));
        fs::write(store.root().join("f.ics"), event("f", "Local edit")).expect("edit local");
        let report = block_on(&store, &mut remote).expect("conflict");

        assert_eq!(report.conflicts, 1);
        assert_eq!(report.pulled, 1);
        assert!(local_summaries(&store)[0].contains("SUMMARY:Remote edit"));
        let copies: Vec<_> = fs::read_dir(store.root().join(CONFLICT_DIR))
            .expect("conflict dir")
            .map(|entry| fs::read_to_string(entry.expect("entry").path()).expect("read"))
            .collect();
        assert_eq!(copies.len(), 1);
        assert!(copies[0].contains("SUMMARY:Local edit"), "{:?}", copies);
    }

    #[test]
    fn first_sync_pairs_by_uid_when_names_differ() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        store
            .create_calendar(
                "local-name.ics",
                &CalendarFile::parse(&event("same", "Mine")).expect("fixture"),
            )
            .expect("local");
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}server-name.ics"), event("same", "Mine"));

        let report = block_on(&store, &mut remote).expect("sync");

        assert_eq!((report.pulled, report.pushed), (0, 0));
        assert_eq!(store.list_calendars().expect("names"), ["local-name.ics"]);
    }

    #[test]
    fn a_failed_remote_read_leaves_the_local_resource_untouched() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        let href = format!("{CALENDAR}failed.ics");
        remote.insert(&href, event("failed", "Remote"));
        block_on(&store, &mut remote).expect("initial");
        assert!(store.root().join("failed.ics").is_file());

        remote.failed.insert(href);
        let report = block_on(&store, &mut remote).expect("failed fetch");

        assert_eq!(report.deleted_local, 0, "{:?}", report.warnings);
        assert!(store.root().join("failed.ics").is_file());
        assert!(
            report
                .warnings
                .iter()
                .any(|line| line.contains("remote resource could not be read")),
            "{:?}",
            report.warnings
        );
    }

    #[test]
    fn renaming_a_local_resource_does_not_delete_it_on_the_next_sync() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}old.ics"), event("renamed", "Moved"));
        block_on(&store, &mut remote).expect("initial");

        fs::rename(store.root().join("old.ics"), store.root().join("new.ics")).expect("rename");
        let report = block_on(&store, &mut remote).expect("rename sync");
        assert_eq!(report.deleted_remote, 1, "{:?}", report.warnings);
        assert_eq!(report.pushed, 1, "{:?}", report.warnings);
        assert!(!remote.resources.contains_key(&format!("{CALENDAR}old.ics")));
        assert!(
            remote
                .data(&format!("{CALENDAR}new.ics"))
                .contains("SUMMARY:Moved")
        );

        let report = block_on(&store, &mut remote).expect("second sync");
        assert_eq!(report.deleted_local, 0, "{:?}", report.warnings);
        assert!(store.root().join("new.ics").is_file());
    }

    #[test]
    fn a_duplicate_uid_on_the_first_sync_is_uploaded_once() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let calendar = CalendarFile::parse(&event("copy", "Copy")).expect("fixture");
        store.create_calendar("a.ics", &calendar).expect("first");
        store.create_calendar("copy.ics", &calendar).expect("copy");
        let mut remote = FakeRemote::default();

        let report = block_on(&store, &mut remote).expect("sync");

        assert_eq!(report.pushed, 1, "{:?}", report.warnings);
        assert_eq!(remote.resources.len(), 1, "{:?}", report.warnings);
        assert!(
            report
                .warnings
                .iter()
                .any(|line| line.contains("already belongs")),
            "{:?}",
            report.warnings
        );
    }

    #[test]
    fn invalid_state_reconciles_without_deleting() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        store
            .create_calendar(
                "g.ics",
                &CalendarFile::parse(&event("g", "Keep")).expect("fixture"),
            )
            .expect("local");
        fs::write(store.root().join(STATE_FILE), "{not json").expect("bad state");
        let mut remote = FakeRemote::default();

        let report = block_on(&store, &mut remote).expect("sync");

        assert_eq!(report.pushed, 1);
        assert!(store.root().join("g.ics").is_file());
        assert!(
            report
                .warnings
                .iter()
                .any(|line| line.contains("unreadable sync state"))
        );
    }

    #[test]
    fn unreadable_local_resources_do_not_block_the_rest() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        fs::write(store.root().join("bad.ics"), "not a calendar").expect("bad");
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}good.ics"), event("good", "Good"));

        let report = block_on(&store, &mut remote).expect("sync");

        assert_eq!(report.pulled, 1);
        assert!(store.root().join("good.ics").is_file());
        assert!(report.warnings.iter().any(|line| line.contains("bad.ics")));
    }

    #[test]
    fn remote_href_without_a_valid_ics_name_falls_back_to_uid() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(
            &format!("{CALENDAR}item-1"),
            event("uid-event", "No extension"),
        );

        let report = block_on(&store, &mut remote).expect("sync");

        assert_eq!(report.pulled, 1);
        assert_eq!(store.list_calendars().expect("names"), ["uid-event.ics"]);
    }

    #[test]
    fn state_for_another_collection_does_not_delete_local_files() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        store
            .create_calendar(
                "i.ics",
                &CalendarFile::parse(&event("i", "Keep me")).expect("fixture"),
            )
            .expect("local");
        let state = SyncState {
            collection: "https://other.example /other/".to_string(),
            entries: BTreeMap::from([(
                format!("{CALENDAR}i.ics"),
                StateEntry {
                    local: "i.ics".to_string(),
                    etag: "\"old\"".to_string(),
                    hash: "stale".to_string(),
                },
            )]),
        };
        fs::write(
            store.root().join(STATE_FILE),
            serde_json::to_string(&state).expect("state json"),
        )
        .expect("state");
        let mut remote = FakeRemote::default();

        let report = block_on(&store, &mut remote).expect("sync");

        assert!(store.root().join("i.ics").is_file());
        assert_eq!(report.pushed, 1);
        assert!(
            report
                .warnings
                .iter()
                .any(|line| line.contains("another collection"))
        );
    }

    #[test]
    fn a_duplicate_local_uid_does_not_steal_the_tracked_remote() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}a.ics"), event("shared", "Shared"));
        block_on(&store, &mut remote).expect("initial");
        fs::copy(store.root().join("a.ics"), store.root().join("copy.ics")).expect("copy");

        let report = block_on(&store, &mut remote).expect("sync");

        assert!(
            report
                .warnings
                .iter()
                .any(|line| line.contains("already belongs")),
            "{:?}",
            report.warnings
        );
        assert_eq!(remote.resources.len(), 1);
        let state: SyncState = serde_json::from_str(
            &fs::read_to_string(store.root().join(STATE_FILE)).expect("state"),
        )
        .expect("state json");
        assert_eq!(state.entries[&format!("{CALENDAR}a.ics")].local, "a.ics");
    }

    #[test]
    fn stale_conditional_write_is_reported_and_keeps_local_bytes() {
        let dir = tempfile::tempdir().expect("temp");
        let store = store(&dir);
        let mut remote = FakeRemote::default();
        remote.insert(&format!("{CALENDAR}h.ics"), event("h", "Base"));
        block_on(&store, &mut remote).expect("initial");

        fs::write(store.root().join("h.ics"), event("h", "Local edit")).expect("edit");
        remote.reject_update = true;
        let report = block_on(&store, &mut remote).expect("sync");

        assert_eq!(report.pushed, 0);
        assert!(
            report
                .warnings
                .iter()
                .any(|line| line.contains("precondition"))
        );
        assert!(local_summaries(&store)[0].contains("SUMMARY:Local edit"));
    }

    #[test]
    fn server_urls_reject_credentials_and_query_parts() {
        assert!(parse_server("http://127.0.0.1:5232").is_ok());
        assert!(parse_server("https://cloud.example/dav").is_ok());

        for server in [
            "http://user:secret@cloud.example",
            "http://cloud.example/dav?token=x",
            "http://cloud.example/dav#fragment",
        ] {
            let Err(SyncError::InvalidServer(message)) = parse_server(server) else {
                panic!("accepted {server}");
            };
            assert!(!message.contains("secret"), "{message}");
        }
        assert_eq!(
            redact_userinfo("http://user:p@ss@cloud.example/dav"),
            "http://<redacted>@cloud.example/dav"
        );
    }

    #[test]
    fn discovery_uses_one_calendar_and_names_the_rest() {
        let Err(SyncError::Discovery(message)) = pick_calendar(&[]) else {
            panic!("empty discovery");
        };
        assert!(message.contains("no calendars"), "{message}");

        let one = CalendarCollection {
            href: "/calendars/a/".into(),
            name: "A".into(),
        };
        assert_eq!(
            pick_calendar(std::slice::from_ref(&one)).expect("one"),
            "/calendars/a/"
        );

        let many = [
            one,
            CalendarCollection {
                href: "/calendars/b/".into(),
                name: "B".into(),
            },
        ];
        let Err(SyncError::Discovery(message)) = pick_calendar(&many) else {
            panic!("several discovery");
        };
        assert!(
            message.contains("2 calendars") && message.contains("A, B"),
            "{message}"
        );
    }

    #[test]
    fn discovered_calendar_name_falls_back_to_the_href() {
        let found = FoundCollection {
            href: "/calendars/user/work".into(),
            etag: None,
            supports_sync: false,
            properties: vec![(&names::DISPLAY_NAME, Some(" Work ".into()))],
        };
        let collection = calendar_collection(found);
        assert_eq!(collection.href, "/calendars/user/work/");
        assert_eq!(collection.name, "Work");

        let found = FoundCollection {
            href: "/calendars/user/work/".into(),
            etag: None,
            supports_sync: false,
            properties: vec![(&names::DISPLAY_NAME, None)],
        };
        assert_eq!(calendar_collection(found).name, "work");
    }
}
