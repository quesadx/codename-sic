use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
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
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    /// The spelling `settings.json` uses.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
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

/// A settings write that was refused instead of losing the user's file.
#[derive(Debug, thiserror::Error)]
pub enum SaveSettingsError {
    #[error("settings.json must contain one JSON object")]
    NotAnObject,
    #[error("the vault path is not valid UTF-8")]
    PathNotUtf8,
    #[error("could not write {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not serialize settings: {0}")]
    Serialize(#[from] serde_json_lenient::Error),
}

impl AppPaths {
    /// Write the vault path into `settings.json`, keeping every other field.
    ///
    /// A malformed file is left untouched rather than replaced, so the user's text can
    /// be fixed by hand. Comments in an existing JSONC file are not preserved; see the
    /// shortcut note on [`write_atomic`].
    pub fn save_vault(&self, vault: &Path) -> Result<(), SaveSettingsError> {
        let vault = vault.to_str().ok_or(SaveSettingsError::PathNotUtf8)?;
        self.save_setting("vault", Value::String(vault.to_owned()))
    }

    /// Write the theme into `settings.json`, keeping every other field.
    pub fn save_theme(&self, theme: Theme) -> Result<(), SaveSettingsError> {
        self.save_setting("theme", Value::String(theme.as_str().to_owned()))
    }

    /// Read-modify-write one top-level field of `settings.json`.
    fn save_setting(&self, key: &str, value: Value) -> Result<(), SaveSettingsError> {
        let path = self.config_dir().join("settings.json");
        let mut settings = match fs::read_to_string(&path) {
            Ok(text) => match serde_json_lenient::from_str(&text) {
                Ok(Value::Object(settings)) => settings,
                _ => return Err(SaveSettingsError::NotAnObject),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Map::new(),
            Err(source) => return Err(SaveSettingsError::Io { path, source }),
        };
        settings.insert(key.to_owned(), value);
        let text = serde_json_lenient::to_string_pretty(&Value::Object(settings))?;
        write_atomic(&path, text.as_bytes())
            .map_err(|source| SaveSettingsError::Io { path, source })
    }
}

// shortcut: the settings rewrite drops JSONC comments, upgrade when settings
// need comment-preserving edits.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "state file has no parent")
    })?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("state");
    let temp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        // Windows cannot rename over a file that is still open.
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

impl Config {
    /// Read both files without creating or rewriting them. Bad input only warns.
    ///
    /// Each settings section is parsed on its own, so one bad value does not discard the
    /// vault or theme settings around it.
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
            .filter(|key| !matches!(key.as_str(), "vault" | "theme"))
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
        let raw_keymap: KeymapFile =
            load_json(&config_dir.join("keymap.json"), "keymap").unwrap_or_default();
        Self {
            settings: Settings {
                vault,
                theme: optional_field::<Theme>(&settings, "theme", &settings_path)
                    .unwrap_or_default(),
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
    fn disabled_sync_settings_are_ignored_without_hiding_known_settings() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"vault":"./vault","theme":"system","caldav":42,"sync":{"provider":"webdav","endpoint":"https://cloud.example/dav"}}"#,
        )
        .expect("settings fixture");

        let config = Config::load(&paths(temp.path()));

        assert_eq!(config.settings.vault, Some(temp.path().join("vault")));
        assert_eq!(config.settings.theme, Theme::Dark);
    }

    #[test]
    fn vault_paths_resolve_against_config_or_home() {
        let config_dir = Path::new("/config/ksic");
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
    fn save_vault_keeps_other_fields_and_reloads() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"theme":"light","futureOption":true}"#,
        )
        .expect("settings fixture");

        paths(temp.path())
            .save_vault(Path::new("/vaults/notes"))
            .expect("save vault");

        let config = Config::load(&paths(temp.path()));
        assert_eq!(config.settings.vault, Some(PathBuf::from("/vaults/notes")));
        assert_eq!(config.settings.theme, Theme::Light);
        let saved: Value = serde_json_lenient::from_str(
            &fs::read_to_string(temp.path().join("settings.json")).expect("saved settings"),
        )
        .expect("saved settings parse");
        assert_eq!(saved["futureOption"], Value::Bool(true));
    }

    #[test]
    fn save_vault_creates_missing_settings() {
        let temp = fixture();

        paths(temp.path())
            .save_vault(Path::new("/vaults/notes"))
            .expect("save vault");

        assert_eq!(
            Config::load(&paths(temp.path())).settings.vault,
            Some(PathBuf::from("/vaults/notes"))
        );
        assert_eq!(fs::read_dir(temp.path()).expect("config dir").count(), 1);
    }

    #[test]
    fn save_theme_keeps_other_fields_and_reloads() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"vault":"/vaults/notes","futureOption":true}"#,
        )
        .expect("settings fixture");

        paths(temp.path())
            .save_theme(Theme::Light)
            .expect("save theme");

        let config = Config::load(&paths(temp.path()));
        assert_eq!(config.settings.theme, Theme::Light);
        assert_eq!(config.settings.vault, Some(PathBuf::from("/vaults/notes")));
    }

    #[test]
    fn save_vault_refuses_to_overwrite_a_malformed_file() {
        let temp = fixture();
        let broken = r#"{"vault": "./notes", "#;
        fs::write(temp.path().join("settings.json"), broken).expect("settings fixture");

        assert!(matches!(
            paths(temp.path()).save_vault(Path::new("/vaults/notes")),
            Err(SaveSettingsError::NotAnObject)
        ));

        assert_eq!(
            fs::read_to_string(temp.path().join("settings.json")).expect("settings"),
            broken
        );
    }
}
