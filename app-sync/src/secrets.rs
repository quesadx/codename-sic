//! Keyring-held secrets for CalDAV, WebDAV and GitHub.
//!
//! A non-empty environment variable overrides the keyring for that process and is never
//! written back. Without a Secret Service the caller gets a clear error and can still run
//! on the environment.

use std::str::FromStr;
use std::sync::OnceLock;

/// Fixed service name in the OS keyring.
pub const SERVICE: &str = "sic";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretKind {
    CalDav,
    WebDav,
    GitHub,
    /// Google Drive OAuth refresh token; keyring only.
    GoogleDrive,
    GoogleClientSecret,
}

impl SecretKind {
    pub const ALL: [Self; 5] = [
        Self::CalDav,
        Self::WebDav,
        Self::GitHub,
        Self::GoogleDrive,
        Self::GoogleClientSecret,
    ];

    /// Fixed keyring user name and CLI name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CalDav => "caldav",
            Self::WebDav => "webdav",
            Self::GitHub => "github",
            Self::GoogleDrive => "google-drive",
            Self::GoogleClientSecret => "google-client-secret",
        }
    }

    /// Environment override for headless use and tests.
    ///
    /// The refresh token has none: D-0033 keeps it in the keyring only.
    pub fn env_var(self) -> Option<&'static str> {
        match self {
            Self::CalDav => Some("SIC_CALDAV_PASSWORD"),
            Self::WebDav => Some("SIC_WEBDAV_PASSWORD"),
            Self::GitHub => Some("SIC_GITHUB_TOKEN"),
            Self::GoogleClientSecret => Some("SIC_GOOGLE_CLIENT_SECRET"),
            Self::GoogleDrive => None,
        }
    }
}

impl FromStr for SecretKind {
    type Err = SecretError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "caldav" => Ok(Self::CalDav),
            "webdav" => Ok(Self::WebDav),
            "github" => Ok(Self::GitHub),
            "google-drive" => Ok(Self::GoogleDrive),
            "google-client-secret" => Ok(Self::GoogleClientSecret),
            _ => Err(SecretError::UnknownKind(value.to_owned())),
        }
    }
}

/// A secret value whose `Debug` never prints the value.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Secret(***)")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error(
        "unknown secret name {0:?}; use caldav, webdav, github, google-drive or google-client-secret"
    )]
    UnknownKind(String),
    #[error("the OS keyring is unavailable: {reason}; {hint}")]
    Unavailable { hint: String, reason: String },
    #[error("cannot {action} the {secret} secret in the OS keyring: {reason}")]
    Keyring {
        action: &'static str,
        secret: &'static str,
        reason: String,
    },
}

/// Store a secret. Environment overrides are never imported here.
pub fn set(kind: SecretKind, value: &str) -> Result<(), SecretError> {
    entry(kind)?
        .set_password(value)
        .map_err(|error| map_error(kind, "store", error))
}

/// Read a secret from the keyring only; absence is `Ok(None)`.
pub fn get(kind: SecretKind) -> Result<Option<Secret>, SecretError> {
    match entry(kind)?.get_password() {
        Ok(value) => Ok(Some(Secret(value))),
        Err(keyring_core::Error::NoEntry) => Ok(None),
        Err(error) => Err(map_error(kind, "read", error)),
    }
}

/// Whether the keyring holds a secret, without reading its value.
pub fn status(kind: SecretKind) -> Result<bool, SecretError> {
    match entry(kind)?.get_credential() {
        Ok(_) => Ok(true),
        Err(keyring_core::Error::NoEntry) => Ok(false),
        Err(error) => Err(map_error(kind, "read", error)),
    }
}

/// Delete a secret; `false` when it was already absent.
pub fn delete(kind: SecretKind) -> Result<bool, SecretError> {
    match entry(kind)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring_core::Error::NoEntry) => Ok(false),
        Err(error) => Err(map_error(kind, "delete", error)),
    }
}

/// Resolve a secret for this run: a non-empty environment variable wins, otherwise the
/// keyring is read. `Ok(None)` means neither source has one.
pub fn resolve(kind: SecretKind) -> Result<Option<Secret>, SecretError> {
    resolve_with(kind, |name| std::env::var(name).ok())
}

fn resolve_with(
    kind: SecretKind,
    env: impl Fn(&str) -> Option<String>,
) -> Result<Option<Secret>, SecretError> {
    if let Some(name) = kind.env_var()
        && let Some(value) = env(name).filter(|value| !value.is_empty())
    {
        return Ok(Some(Secret(value)));
    }
    get(kind)
}

fn entry(kind: SecretKind) -> Result<keyring_core::Entry, SecretError> {
    init_store(kind)?;
    keyring_core::Entry::new(SERVICE, kind.as_str()).map_err(|error| map_error(kind, "open", error))
}

fn init_store(kind: SecretKind) -> Result<(), SecretError> {
    static INIT: OnceLock<Result<(), String>> = OnceLock::new();
    match INIT.get_or_init(open_store) {
        Ok(()) => Ok(()),
        Err(reason) => Err(unavailable(kind, reason.clone())),
    }
}

fn unavailable(kind: SecretKind, reason: String) -> SecretError {
    let hint = match kind.env_var() {
        Some(name) => format!("set {name} for this run or start the Secret Service"),
        None => "start the Secret Service".to_owned(),
    };
    SecretError::Unavailable { hint, reason }
}

fn open_store() -> Result<(), String> {
    // Tests install the keyring-core mock store before calling in.
    if keyring_core::get_default_store().is_some() {
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    {
        let store =
            zbus_secret_service_keyring_store::Store::new().map_err(|error| error.to_string())?;
        keyring_core::set_default_store(store);
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("no keyring backend is built for this platform".to_owned())
    }
}

fn map_error(kind: SecretKind, action: &'static str, error: keyring_core::Error) -> SecretError {
    match error {
        keyring_core::Error::PlatformFailure(_)
        | keyring_core::Error::NoStorageAccess(_)
        | keyring_core::Error::NoDefaultStore => unavailable(kind, error.to_string()),
        error => SecretError::Keyring {
            action,
            secret: kind.as_str(),
            reason: error.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;

    fn mock() {
        static MOCK: OnceLock<()> = OnceLock::new();
        MOCK.get_or_init(|| {
            keyring_core::set_default_store(
                keyring_core::mock::Store::new().expect("mock keyring store"),
            );
        });
    }

    #[test]
    fn round_trips_under_fixed_account_names() {
        mock();
        set(SecretKind::CalDav, "test-secret").expect("set");
        let entry = keyring_core::Entry::new(SERVICE, "caldav").expect("fixed entry");
        assert_eq!(entry.get_password().expect("stored value"), "test-secret");

        let secret = get(SecretKind::CalDav).expect("get").expect("present");
        assert_eq!(secret.expose(), "test-secret");
        assert!(!format!("{secret:?}").contains("test-secret"));
        assert!(status(SecretKind::CalDav).expect("status"));

        assert!(delete(SecretKind::CalDav).expect("delete"));
        assert!(!delete(SecretKind::CalDav).expect("already absent"));
        assert_eq!(get(SecretKind::CalDav).expect("get"), None);
        assert!(!status(SecretKind::CalDav).expect("status"));
    }

    #[test]
    fn oauth_secrets_round_trip_and_the_refresh_token_has_no_environment_override() {
        mock();
        assert_eq!(SecretKind::GoogleDrive.env_var(), None);
        assert_eq!(
            SecretKind::GoogleClientSecret.env_var(),
            Some("SIC_GOOGLE_CLIENT_SECRET")
        );
        set(SecretKind::GoogleDrive, "refresh-value").expect("set refresh token");
        assert_eq!(
            get(SecretKind::GoogleDrive)
                .expect("get")
                .expect("present")
                .expose(),
            "refresh-value"
        );
        assert!(delete(SecretKind::GoogleDrive).expect("delete"));
        assert!(!status(SecretKind::GoogleDrive).expect("status"));
    }

    #[test]
    fn environment_wins_and_is_not_imported() {
        mock();
        set(SecretKind::GitHub, "keyring-token").expect("set");

        let secret = resolve_with(SecretKind::GitHub, |_| Some("env-token".to_owned()))
            .expect("resolve")
            .expect("present");
        assert_eq!(secret.expose(), "env-token");
        assert_eq!(
            get(SecretKind::GitHub)
                .expect("get")
                .expect("present")
                .expose(),
            "keyring-token"
        );

        let secret = resolve_with(SecretKind::GitHub, |_| Some(String::new()))
            .expect("resolve")
            .expect("present");
        assert_eq!(secret.expose(), "keyring-token");
        delete(SecretKind::GitHub).expect("delete");
    }

    #[test]
    fn unavailable_store_reports_the_override_without_a_value() {
        mock();
        let entry = entry(SecretKind::WebDav).expect("entry");
        let credential: &keyring_core::mock::Cred =
            entry.as_any().downcast_ref().expect("mock credential");
        credential.set_error(keyring_core::Error::NoDefaultStore);

        let message = get(SecretKind::WebDav)
            .expect_err("unavailable store")
            .to_string();
        assert!(message.contains("OS keyring is unavailable"), "{message}");
        assert!(message.contains("SIC_WEBDAV_PASSWORD"), "{message}");
    }

    #[test]
    #[ignore = "run with SIC_WEBDAV_PASSWORD set and DBUS_SESSION_BUS_ADDRESS pointed at a missing bus"]
    fn environment_override_works_with_an_unavailable_keyring() {
        let expected = std::env::var("SIC_WEBDAV_PASSWORD").expect("SIC_WEBDAV_PASSWORD");
        let secret = resolve(SecretKind::WebDav)
            .expect("environment fallback")
            .expect("present");
        assert_eq!(secret.expose(), expected);
    }
}
