use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json_lenient::{Map, Value};

use crate::AppPaths;

/// Startup settings loaded from the app-runtime config directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub vault: Option<PathBuf>,
    pub theme: Theme,
    pub caldav: Option<CalDav>,
    pub sync: Option<Sync>,
}

/// One CalDAV collection. The password is not part of settings; it comes from the OS
/// keyring, with `SIC_CALDAV_PASSWORD` as a run-only override.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalDav {
    pub server: String,
    pub calendar: String,
    pub username: Option<String>,
}

/// One remote vault collection. The password is not part of settings; it comes from the
/// OS keyring, with `SIC_WEBDAV_PASSWORD` as a run-only override.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sync {
    pub provider: SyncProvider,
    pub endpoint: String,
    pub root: String,
    pub username: Option<String>,
    /// Google OAuth client id; the optional client secret lives in the keyring.
    pub client_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncProvider {
    Webdav,
    Gdrive,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// User keystrokes by GPUI action id. Values replace the built-in bindings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keymap {
    pub bindings: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    pub settings: Settings,
    pub keymap: Keymap,
}

impl Config {
    /// Read both files without creating or rewriting them. Bad input only warns.
    ///
    /// Each settings section is parsed on its own, so one bad value does not discard the
    /// vault, calendar or sync settings around it.
    pub fn load(paths: &AppPaths) -> Self {
        let config_dir = paths.config_dir();
        let settings_path = config_dir.join("settings.json");
        let settings = match load_value(&settings_path, "settings") {
            Some(Value::Object(map)) => map,
            Some(_) => {
                tracing::warn!(
                    path = %settings_path.display(),
                    "ignoring settings file: the top level must be an object"
                );
                Map::new()
            }
            None => Map::new(),
        };
        let unknown: Vec<_> = settings
            .keys()
            .filter(|key| !matches!(key.as_str(), "vault" | "theme" | "caldav" | "sync"))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            tracing::warn!(
                path = %settings_path.display(),
                fields = %unknown.join(", "),
                "ignoring unknown settings fields"
            );
        }

        let home = dirs::home_dir();
        let vault = optional_field::<String>(&settings, "vault", &settings_path)
            .as_deref()
            .and_then(|value| {
                resolve_vault(value, config_dir, home.as_deref())
                    .map_err(|error| {
                        tracing::warn!(
                            path = %settings_path.display(),
                            "ignoring vault setting: {error}"
                        );
                    })
                    .ok()
            });
        let caldav =
            optional_field::<CalDavFile>(&settings, "caldav", &settings_path).and_then(|value| {
                if value.server.is_empty()
                    || (!value.calendar.is_empty() && !value.calendar.starts_with('/'))
                {
                    tracing::warn!(
                        path = %settings_path.display(),
                        "ignoring caldav setting: server must be non-empty and calendar empty or an absolute path"
                    );
                    return None;
                }
                Some(CalDav {
                    server: value.server,
                    calendar: value.calendar,
                    username: value.username,
                })
            });
        let sync = optional_field::<SyncFile>(&settings, "sync", &settings_path)
            .and_then(|value| resolve_sync(value, &settings_path));
        let raw_keymap: KeymapFile =
            load_json(&config_dir.join("keymap.json"), "keymap").unwrap_or_default();
        Self {
            settings: Settings {
                vault,
                theme: optional_field::<Theme>(&settings, "theme", &settings_path)
                    .unwrap_or_default(),
                caldav,
                sync,
            },
            keymap: Keymap {
                bindings: raw_keymap
                    .bindings
                    .into_iter()
                    .map(|(action, binding)| (action, binding.into_strings()))
                    .collect(),
            },
        }
    }
}

#[derive(Deserialize)]
struct CalDavFile {
    server: String,
    #[serde(default)]
    calendar: String,
    username: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SyncFile {
    provider: String,
    endpoint: String,
    root: String,
    username: Option<String>,
    client_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Binding {
    One(String),
    Many(Vec<String>),
}

impl Binding {
    fn into_strings(self) -> Vec<String> {
        match self {
            Self::One(key) => vec![key],
            Self::Many(keys) => keys,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(transparent)]
struct KeymapFile {
    bindings: BTreeMap<String, Binding>,
}

fn load_value(path: &Path, kind: &str) -> Option<Value> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(
                path = %path.display(),
                "could not read {kind} file; using built-in defaults: {error}"
            );
            return None;
        }
    };
    match serde_json_lenient::from_str(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            tracing::warn!(
                path = %path.display(),
                "ignoring malformed {kind} file; using built-in defaults: {error}"
            );
            None
        }
    }
}

fn load_json<T: DeserializeOwned>(path: &Path, kind: &str) -> Option<T> {
    let value = load_value(path, kind)?;
    match serde_json_lenient::from_value(value) {
        Ok(value) => Some(value),
        Err(error) => {
            tracing::warn!(
                path = %path.display(),
                "ignoring malformed {kind} file; using built-in defaults: {error}"
            );
            None
        }
    }
}

fn optional_field<T: DeserializeOwned>(
    settings: &Map<String, Value>,
    key: &str,
    path: &Path,
) -> Option<T> {
    let value = settings.get(key)?;
    match serde_json_lenient::from_value::<Option<T>>(value.clone()) {
        Ok(value) => value,
        Err(error) => {
            tracing::warn!(
                path = %path.display(),
                field = key,
                "ignoring settings field; using its default: {error}"
            );
            None
        }
    }
}

fn resolve_sync(value: SyncFile, path: &Path) -> Option<Sync> {
    let provider = match value.provider.as_str() {
        "webdav" => SyncProvider::Webdav,
        "gdrive" => SyncProvider::Gdrive,
        _ => {
            tracing::warn!(
                path = %path.display(),
                provider = %value.provider,
                "ignoring sync setting: provider must be webdav or gdrive"
            );
            return None;
        }
    };
    if !valid_sync_root(&value.root) {
        tracing::warn!(
            path = %path.display(),
            "ignoring sync setting: root must be relative, without dot segments, backslashes or a trailing slash"
        );
        return None;
    }
    let client_id = value.client_id.filter(|id| !id.trim().is_empty());
    match provider {
        SyncProvider::Webdav => {
            if !valid_sync_endpoint(&value.endpoint) {
                tracing::warn!(
                    path = %path.display(),
                    "ignoring sync setting: endpoint must be an absolute http(s) URL with a host and no credentials"
                );
                return None;
            }
        }
        SyncProvider::Gdrive => {
            if value.root.is_empty() {
                tracing::warn!(
                    path = %path.display(),
                    "ignoring sync setting: gdrive needs a root folder, not the whole Drive"
                );
                return None;
            }
            if client_id.is_none() {
                tracing::warn!(
                    path = %path.display(),
                    "ignoring sync setting: gdrive needs a non-empty client_id"
                );
                return None;
            }
        }
    }
    Some(Sync {
        provider,
        endpoint: value.endpoint,
        root: value.root,
        username: value.username.filter(|username| !username.is_empty()),
        client_id,
    })
}

fn valid_sync_endpoint(endpoint: &str) -> bool {
    let Some(rest) = endpoint
        .strip_prefix("http://")
        .or_else(|| endpoint.strip_prefix("https://"))
    else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or_default();
    !authority.is_empty()
        && !authority.contains('@')
        && !endpoint.contains(['?', '#'])
        && !rest.contains(char::is_whitespace)
        && !endpoint.chars().any(char::is_control)
}

fn valid_sync_root(root: &str) -> bool {
    if root.is_empty() {
        return true;
    }
    if root.trim() != root || root.starts_with('/') || root.ends_with('/') || root.contains('\\') {
        return false;
    }
    root.split('/')
        .all(|segment| !segment.is_empty() && !matches!(segment, "." | ".."))
}

fn resolve_vault(
    value: &str,
    config_dir: &Path,
    home: Option<&Path>,
) -> Result<PathBuf, &'static str> {
    let path = Path::new(value);
    if value == "~" {
        return home
            .map(Path::to_path_buf)
            .ok_or("cannot expand ~ because the home directory is unavailable");
    }
    if let Ok(relative) = path.strip_prefix("~") {
        return home
            .map(|home| home.join(relative))
            .ok_or("cannot expand ~ because the home directory is unavailable");
    }
    if value.starts_with('~') {
        return Err("use an absolute path, a relative path, ~, or ~/path");
    }
    Ok(if path.is_absolute() {
        path.to_path_buf()
    } else {
        config_dir.join(path)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp config dir");
        fs::create_dir_all(temp.path()).expect("config dir");
        temp
    }

    fn paths(config: &Path) -> AppPaths {
        AppPaths::from_dirs(config.to_path_buf(), "/data".into(), "/state".into())
    }

    #[test]
    fn comments_trailing_commas_and_both_binding_forms_parse() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{
                // Relative to this config directory.
                "vault": "./vault",
                "theme": "light",
            }"#,
        )
        .expect("settings fixture");
        fs::write(
            temp.path().join("keymap.json"),
            r#"{
                /* GPUI action ids. */
                "palette::OpenNotes": "ctrl-o",
                "note::SaveNote": ["ctrl-s", "ctrl-shift-s",],
            }"#,
        )
        .expect("keymap fixture");

        let config = Config::load(&paths(temp.path()));

        assert_eq!(
            config.settings,
            Settings {
                vault: Some(temp.path().join("vault")),
                theme: Theme::Light,
                caldav: None,
                sync: None,
            }
        );
        assert_eq!(config.keymap.bindings["palette::OpenNotes"], ["ctrl-o"]);
        assert_eq!(
            config.keymap.bindings["note::SaveNote"],
            ["ctrl-s", "ctrl-shift-s"]
        );
    }

    #[test]
    fn malformed_files_fall_back_independently() {
        let temp = fixture();
        fs::write(temp.path().join("settings.json"), "{").expect("bad settings");
        fs::write(
            temp.path().join("keymap.json"),
            r#"{"palette::OpenNotes": 42}"#,
        )
        .expect("bad keymap");

        assert_eq!(Config::load(&paths(temp.path())), Config::default());

        fs::write(temp.path().join("settings.json"), r#"{"theme":"light"}"#)
            .expect("valid settings");
        let config = Config::load(&paths(temp.path()));
        assert_eq!(config.settings.theme, Theme::Light);
        assert!(config.keymap.bindings.is_empty());
    }

    #[test]
    fn missing_files_are_not_created() {
        let temp = fixture();

        let config = Config::load(&paths(temp.path()));

        assert_eq!(config, Config::default());
        assert_eq!(fs::read_dir(temp.path()).expect("config dir").count(), 0);
    }

    #[test]
    fn caldav_settings_need_a_server_and_absolute_calendar() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"caldav":{"server":"http://127.0.0.1:5232","calendar":"/test/calendar/","username":"reader"}}"#,
        )
        .expect("settings fixture");

        let config = Config::load(&paths(temp.path()));
        assert_eq!(
            config.settings.caldav,
            Some(CalDav {
                server: "http://127.0.0.1:5232".into(),
                calendar: "/test/calendar/".into(),
                username: Some("reader".into()),
            })
        );

        fs::write(
            temp.path().join("settings.json"),
            r#"{"caldav":{"server":"http://127.0.0.1:5232","calendar":"relative"}}"#,
        )
        .expect("bad calendar");
        assert_eq!(Config::load(&paths(temp.path())).settings.caldav, None);

        fs::write(
            temp.path().join("settings.json"),
            r#"{"caldav":{"server":"http://127.0.0.1:5232","username":"reader"}}"#,
        )
        .expect("discovered calendar");
        assert_eq!(
            Config::load(&paths(temp.path())).settings.caldav,
            Some(CalDav {
                server: "http://127.0.0.1:5232".into(),
                calendar: String::new(),
                username: Some("reader".into()),
            })
        );
    }

    #[test]
    fn unknown_settings_fields_do_not_hide_known_settings() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"theme":"light","futureOption":true}"#,
        )
        .expect("settings fixture");

        let config = Config::load(&paths(temp.path()));

        assert_eq!(config.settings.theme, Theme::Light);
        assert_eq!(config.settings.vault, None);
    }

    #[test]
    fn one_bad_value_does_not_discard_the_other_settings() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"vault":"./vault","theme":"system","caldav":42,"sync":{"provider":"webdav","endpoint":"https://cloud.example/dav"}}"#,
        )
        .expect("settings fixture");

        let config = Config::load(&paths(temp.path()));

        assert_eq!(config.settings.vault, Some(temp.path().join("vault")));
        assert_eq!(config.settings.theme, Theme::Dark);
        assert_eq!(config.settings.caldav, None);
        assert!(config.settings.sync.is_some());
    }

    #[test]
    fn vault_paths_resolve_against_config_or_home() {
        let config_dir = Path::new("/config/sic");
        let home = Path::new("/home/reader");

        assert_eq!(
            resolve_vault("/vaults/notes", config_dir, Some(home)),
            Ok(PathBuf::from("/vaults/notes"))
        );
        assert_eq!(
            resolve_vault("../vault", config_dir, Some(home)),
            Ok(config_dir.join("../vault"))
        );
        assert_eq!(resolve_vault("~", config_dir, Some(home)), Ok(home.into()));
        assert_eq!(
            resolve_vault("~/notes", config_dir, Some(home)),
            Ok(home.join("notes"))
        );
        assert!(resolve_vault("~", config_dir, None).is_err());
        assert!(resolve_vault("~other/notes", config_dir, Some(home)).is_err());
    }

    #[test]
    fn webdav_sync_settings_need_a_provider_endpoint_and_relative_root() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"sync":{"provider":"webdav","endpoint":"https://cloud.example/remote.php/dav","root":"sic/vault","username":"reader","password":"ignored"}}"#,
        )
        .expect("settings fixture");

        assert_eq!(
            Config::load(&paths(temp.path())).settings.sync,
            Some(Sync {
                provider: SyncProvider::Webdav,
                endpoint: "https://cloud.example/remote.php/dav".into(),
                root: "sic/vault".into(),
                username: Some("reader".into()),
                client_id: None,
            })
        );

        for sync in [
            r#"{"provider":"drive","endpoint":"https://cloud.example/dav"}"#,
            r#"{"provider":"webdav","endpoint":"cloud.example"}"#,
            r#"{"provider":"webdav","endpoint":"ftp://cloud.example/dav"}"#,
            r#"{"provider":"webdav","endpoint":"http://user:pass@cloud.example/dav"}"#,
            r#"{"provider":"webdav","endpoint":"https://cloud.example/dav?token=x"}"#,
            r#"{"provider":"webdav","endpoint":"https://cloud.example/dav#fragment"}"#,
            r#"{"provider":"webdav","endpoint":"https://cloud.example/dav path"}"#,
            r#"{"provider":"webdav","endpoint":"https://cloud.example/dav","root":"/sic"}"#,
            r#"{"provider":"webdav","endpoint":"https://cloud.example/dav","root":"sic/../vault"}"#,
            r#"{"provider":"webdav","endpoint":"https://cloud.example/dav","root":"sic/"}"#,
        ] {
            fs::write(
                temp.path().join("settings.json"),
                format!(r#"{{"theme":"light","sync":{sync}}}"#),
            )
            .expect("invalid sync fixture");
            let config = Config::load(&paths(temp.path()));
            assert_eq!(config.settings.sync, None, "{sync}");
            assert_eq!(config.settings.theme, Theme::Light, "{sync}");
        }

        fs::write(
            temp.path().join("settings.json"),
            r#"{"sync":{"provider":"webdav","endpoint":"http://127.0.0.1:8080/dav","root":"","username":""}}"#,
        )
        .expect("minimal sync fixture");
        assert_eq!(
            Config::load(&paths(temp.path())).settings.sync,
            Some(Sync {
                provider: SyncProvider::Webdav,
                endpoint: "http://127.0.0.1:8080/dav".into(),
                root: String::new(),
                username: None,
                client_id: None,
            })
        );
    }

    #[test]
    fn gdrive_sync_settings_need_a_root_folder_and_client_id() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"sync":{"provider":"gdrive","root":"sic/vault","client_id":"123.apps.googleusercontent.com"}}"#,
        )
        .expect("settings fixture");

        assert_eq!(
            Config::load(&paths(temp.path())).settings.sync,
            Some(Sync {
                provider: SyncProvider::Gdrive,
                endpoint: String::new(),
                root: "sic/vault".into(),
                username: None,
                client_id: Some("123.apps.googleusercontent.com".into()),
            })
        );

        for sync in [
            r#"{"provider":"gdrive","root":"","client_id":"id"}"#,
            r#"{"provider":"gdrive","root":"sic/vault"}"#,
            r#"{"provider":"gdrive","root":"sic/vault","client_id":"  "}"#,
        ] {
            fs::write(
                temp.path().join("settings.json"),
                format!(r#"{{"theme":"light","sync":{sync}}}"#),
            )
            .expect("invalid gdrive fixture");
            let config = Config::load(&paths(temp.path()));
            assert_eq!(config.settings.sync, None, "{sync}");
            assert_eq!(config.settings.theme, Theme::Light, "{sync}");
        }
    }
}
