use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json_lenient::Value;

use crate::AppPaths;

/// Startup settings loaded from the app-runtime config directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub vault: Option<PathBuf>,
    pub theme: Theme,
    pub caldav: Option<CalDav>,
}

/// One CalDAV collection. The password is not part of settings; it comes from
/// `SIC_CALDAV_PASSWORD` at sync time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalDav {
    pub server: String,
    pub calendar: String,
    pub username: Option<String>,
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
    pub fn load(paths: &AppPaths) -> Self {
        let config_dir = paths.config_dir();
        let raw: SettingsFile =
            load_json(&config_dir.join("settings.json"), "settings").unwrap_or_default();
        if !raw.unknown.is_empty() {
            let fields = raw.unknown.keys().map(String::as_str).collect::<Vec<_>>();
            tracing::warn!(
                path = %config_dir.join("settings.json").display(),
                fields = %fields.join(", "),
                "ignoring unknown settings fields"
            );
        }

        let home = dirs::home_dir();
        let vault = raw.vault.as_deref().and_then(|value| {
            resolve_vault(value, config_dir, home.as_deref())
                .map_err(|error| {
                    tracing::warn!(
                        path = %config_dir.join("settings.json").display(),
                        "ignoring vault setting: {error}"
                    );
                })
                .ok()
        });
        let caldav = raw.caldav.and_then(|value| {
            if value.server.is_empty()
                || (!value.calendar.is_empty() && !value.calendar.starts_with('/'))
            {
                tracing::warn!(
                    path = %config_dir.join("settings.json").display(),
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
        let raw_keymap: KeymapFile =
            load_json(&config_dir.join("keymap.json"), "keymap").unwrap_or_default();
        Self {
            settings: Settings {
                vault,
                theme: raw.theme,
                caldav,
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

#[derive(Default, Deserialize)]
#[serde(default)]
struct SettingsFile {
    vault: Option<String>,
    theme: Theme,
    caldav: Option<CalDavFile>,
    #[serde(flatten)]
    unknown: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct CalDavFile {
    server: String,
    #[serde(default)]
    calendar: String,
    username: Option<String>,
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

fn load_json<T: DeserializeOwned>(path: &Path, kind: &str) -> Option<T> {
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
}
