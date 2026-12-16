use app_core::fs;
use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json_lenient::{Map, Value};

use crate::AppPaths;

/// The vault note capture appends to when no other target applies.
pub const DEFAULT_INBOX: &str = "Inbox.md";
pub const DEFAULT_DAILY_FOLDER: &str = "Daily";

/// Startup settings: `<vault>/.ksic/settings.json`, else the config directory's file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Always read from the config directory: it is needed before any vault is open.
    pub vault: Option<PathBuf>,
    pub theme: Theme,
    /// Vault-relative path of the capture inbox note.
    pub inbox: String,
    /// Vault-relative folder of daily notes, one `YYYY-MM-DD.md` per day.
    pub daily_folder: String,
    /// Folder whose direct children that hold `.git` are offered as course repositories.
    pub repos_root: Option<PathBuf>,
    /// Editor text size in px at 100% UI zoom.
    pub editor_font_size: u16,
    /// The Garden's time of day: the local clock, or one pinned moment.
    pub garden_time: GardenTime,
    /// How strongly daylight colours the Garden, 0 (off) to 100.
    pub garden_daylight: u8,
}

impl Settings {
    pub const EDITOR_FONT_SIZE_DEFAULT: u16 = 14;
    pub const EDITOR_FONT_SIZE_MIN: u16 = 8;
    pub const EDITOR_FONT_SIZE_MAX: u16 = 32;
    pub const EDITOR_FONT_SIZE_STEP: u16 = 1;
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            vault: None,
            theme: Theme::default(),
            inbox: DEFAULT_INBOX.to_owned(),
            daily_folder: DEFAULT_DAILY_FOLDER.to_owned(),
            repos_root: None,
            editor_font_size: Self::EDITOR_FONT_SIZE_DEFAULT,
            garden_time: GardenTime::Auto,
            garden_daylight: 100,
        }
    }
}

/// When the Garden thinks it is: follow the clock, or hold one minute of the day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GardenTime {
    #[default]
    Auto,
    /// Minutes after local midnight, 0..1440.
    At(u16),
}

impl GardenTime {
    /// The named moments, in the order [`next`](Self::next) walks them.
    pub const PRESETS: [(&'static str, u16); 5] = [
        ("dawn", 6 * 60),
        ("day", 12 * 60),
        ("golden", 18 * 60),
        ("dusk", 20 * 60),
        ("night", 0),
    ];

    /// `auto`, a preset name, or `HH:MM`.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        if text == "auto" {
            return Some(Self::Auto);
        }
        if let Some((_, minutes)) = Self::PRESETS.iter().find(|(name, _)| *name == text) {
            return Some(Self::At(*minutes));
        }
        let (hours, minutes) = text.split_once(':')?;
        let (hours, minutes) = (hours.parse::<u16>().ok()?, minutes.parse::<u16>().ok()?);
        (hours < 24 && minutes < 60).then_some(Self::At(hours * 60 + minutes))
    }

    /// The spelling `settings.json` uses; [`parse`](Self::parse) reads it back.
    pub fn as_string(self) -> String {
        match self {
            Self::Auto => "auto".to_owned(),
            Self::At(at) => Self::PRESETS
                .iter()
                .find(|(_, minutes)| *minutes == at)
                .map_or_else(
                    || format!("{:02}:{:02}", at / 60, at % 60),
                    |(name, _)| (*name).to_owned(),
                ),
        }
    }

    /// The next stop of the cycle auto, dawn, day, golden, dusk, night; a custom
    /// time goes back to auto.
    pub fn next(self) -> Self {
        let Self::At(at) = self else {
            return Self::At(Self::PRESETS[0].1);
        };
        match Self::PRESETS.iter().position(|(_, minutes)| *minutes == at) {
            Some(index) if index + 1 < Self::PRESETS.len() => Self::At(Self::PRESETS[index + 1].1),
            _ => Self::Auto,
        }
    }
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
    /// Files that could not be read or parsed. Defaults were used and the files were
    /// left untouched; the UI shows these so the user can fix them.
    pub warnings: Vec<String>,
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
        let path = self.config_dir().join("settings.json");
        save_setting(&path, "vault", Value::String(vault.to_owned()))
    }

    /// Write the theme into the settings file in effect for `vault`, keeping every
    /// other field. A vault never gets a `.ksic/settings.json` from this call: without
    /// one, the config directory's file is the one written.
    pub fn save_theme(&self, vault: Option<&Path>, theme: Theme) -> Result<(), SaveSettingsError> {
        let path = self.vault_file(vault, "settings.json");
        save_setting(&path, "theme", Value::String(theme.as_str().to_owned()))
    }

    /// Write the Garden's time into the settings file in effect for `vault`, as
    /// [`save_theme`](Self::save_theme) does.
    pub fn save_garden_time(
        &self,
        vault: Option<&Path>,
        time: GardenTime,
    ) -> Result<(), SaveSettingsError> {
        let path = self.vault_file(vault, "settings.json");
        save_setting(&path, "garden_time", Value::String(time.as_string()))
    }

    /// Write the repositories folder into the settings file in effect for `vault`, as
    /// [`save_theme`](Self::save_theme) does.
    pub fn save_repos_root(
        &self,
        vault: Option<&Path>,
        root: &Path,
    ) -> Result<(), SaveSettingsError> {
        let root = root.to_str().ok_or(SaveSettingsError::PathNotUtf8)?;
        let path = self.vault_file(vault, "settings.json");
        save_setting(&path, "repos_root", Value::String(root.to_owned()))
    }

    /// Write the editor font size into the settings file in effect for `vault`, as
    /// [`save_theme`](Self::save_theme) does.
    pub fn save_editor_font_size(
        &self,
        vault: Option<&Path>,
        size: u16,
    ) -> Result<(), SaveSettingsError> {
        let path = self.vault_file(vault, "settings.json");
        save_setting(&path, "editor_font_size", Value::from(u64::from(size)))
    }

    /// The file in effect for `name`: the vault's `.ksic/` copy when it exists, else the
    /// config directory's. The old files are the read-through fallback and are never
    /// moved or deleted.
    pub fn vault_file(&self, vault: Option<&Path>, name: &str) -> PathBuf {
        vault
            .map(|root| crate::workspace::ksic_dir(root).join(name))
            .filter(|path| app_core::fs::path_exists(path))
            .unwrap_or_else(|| self.config_dir().join(name))
    }

    /// [`vault_file`](Self::vault_file), creating `starter` first when no copy exists, so
    /// a user can open a file that was never written. The new file goes to the vault's
    /// `.ksic/` when there is a vault, else the config directory. An existing file is
    /// never touched.
    pub fn ensure_vault_file(
        &self,
        vault: Option<&Path>,
        name: &str,
        starter: &str,
    ) -> std::io::Result<PathBuf> {
        let existing = self.vault_file(vault, name);
        if app_core::fs::path_exists(&existing) {
            return Ok(existing);
        }
        let path = vault
            .map(|root| crate::workspace::ksic_dir(root).join(name))
            .unwrap_or(existing);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        write_atomic(&path, starter.as_bytes())?;
        Ok(path)
    }
}

/// Read-modify-write one top-level field of a settings file.
fn save_setting(path: &Path, key: &str, value: Value) -> Result<(), SaveSettingsError> {
    let mut settings = match fs::read_to_string(path) {
        Ok(text) => match serde_json_lenient::from_str(&text) {
            Ok(Value::Object(settings)) => settings,
            _ => return Err(SaveSettingsError::NotAnObject),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(source) => {
            return Err(SaveSettingsError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    settings.insert(key.to_owned(), value);
    let text = serde_json_lenient::to_string_pretty(&Value::Object(settings))?;
    write_atomic(path, text.as_bytes()).map_err(|source| SaveSettingsError::Io {
        path: path.to_path_buf(),
        source,
    })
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
    // `create_new` never follows a symlink or truncates a file that is already there, so
    // a stale or planted temp name is skipped instead of written through.
    let mut attempt = 0u32;
    let (temp, mut file) = loop {
        let candidate = parent.join(format!(
            ".{name}.{}.{attempt}.tmp",
            app_core::fs::process_tag()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(source) if source.kind() == std::io::ErrorKind::AlreadyExists && attempt < 100 => {
                attempt += 1;
            }
            Err(source) => return Err(source),
        }
    };
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        // Windows cannot rename over a file that is still open.
        drop(file);
        fs::rename(&temp, path)?;
        sync_dir(parent)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Make the rename durable; POSIX does not guarantee it with the file sync alone.
fn sync_dir(directory: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        fs::File::open(directory)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = directory;
        Ok(())
    }
}

impl Config {
    /// Read the settings and keymap for the configured vault.
    pub fn load(paths: &AppPaths) -> Self {
        Self::load_for(paths, None)
    }

    /// Read both files without creating or rewriting them. Bad input only warns.
    ///
    /// `vault` is the vault about to open (a command-line argument); without it the
    /// configured one. Its `.ksic/settings.json` and `.ksic/keymap.json` win when they
    /// exist, otherwise the config directory's files are read, so existing users keep
    /// their bindings. A vault file that exists but cannot be read keeps the defaults
    /// instead of silently falling through to another file.
    ///
    /// Each settings section is parsed on its own, so one bad value does not discard the
    /// vault or theme settings around it.
    pub fn load_for(paths: &AppPaths, vault: Option<&Path>) -> Self {
        let config_dir = paths.config_dir();
        let mut warnings = Vec::new();
        let global_path = config_dir.join("settings.json");
        let global = settings_map(&global_path, &mut warnings);

        // `vault` is only meaningful in the config directory: it is read before any
        // vault is open.
        let home = dirs::home_dir();
        let configured = optional_field::<String>(&global, "vault", &global_path, &mut warnings)
            .as_deref()
            .and_then(|value| {
                resolve_vault(value, config_dir, home.as_deref())
                    .map_err(|error| {
                        warn(
                            &mut warnings,
                            &global_path,
                            format!("ignoring vault {value:?}: {error}"),
                        );
                    })
                    .ok()
            });
        let root = vault.map(Path::to_path_buf).or_else(|| configured.clone());

        let settings_path = paths.vault_file(root.as_deref(), "settings.json");
        let settings = if settings_path == global_path {
            global
        } else {
            settings_map(&settings_path, &mut warnings)
        };
        let unknown: Vec<_> = settings
            .keys()
            .filter(|key| {
                !matches!(
                    key.as_str(),
                    "vault"
                        | "theme"
                        | "inbox"
                        | "daily_folder"
                        | "repos_root"
                        | "editor_font_size"
                        | "garden_time"
                        | "garden_daylight"
                )
            })
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            let message = format!("ignoring unknown settings: {}", unknown.join(", "));
            warn(&mut warnings, &settings_path, message);
        }
        let inbox = optional_field::<String>(&settings, "inbox", &settings_path, &mut warnings)
            .and_then(|value| {
                let valid = valid_inbox(&value);
                if !valid {
                    warn(
                        &mut warnings,
                        &settings_path,
                        format!("ignoring inbox {value:?}: use a vault-relative .md path"),
                    );
                }
                valid.then_some(value)
            })
            .unwrap_or_else(|| DEFAULT_INBOX.to_owned());
        let daily_folder =
            optional_field::<String>(&settings, "daily_folder", &settings_path, &mut warnings)
                .and_then(|value| {
                    let valid = valid_folder(&value);
                    if !valid {
                        warn(
                            &mut warnings,
                            &settings_path,
                            format!("ignoring daily_folder {value:?}: use a vault-relative folder"),
                        );
                    }
                    valid.then_some(value)
                })
                .unwrap_or_else(|| DEFAULT_DAILY_FOLDER.to_owned());
        let repos_root =
            optional_field::<String>(&settings, "repos_root", &settings_path, &mut warnings)
                .and_then(|value| {
                    let path = expand_home(&value);
                    if path.is_none() {
                        warn(
                            &mut warnings,
                            &settings_path,
                            format!("ignoring repos_root {value:?}: use an absolute path or ~/…"),
                        );
                    }
                    path
                });

        let theme = optional_field::<Theme>(&settings, "theme", &settings_path, &mut warnings)
            .unwrap_or_default();
        let editor_font_size =
            optional_field::<u16>(&settings, "editor_font_size", &settings_path, &mut warnings)
                .and_then(|value| {
                    if (Settings::EDITOR_FONT_SIZE_MIN..=Settings::EDITOR_FONT_SIZE_MAX)
                        .contains(&value)
                    {
                        Some(value)
                    } else {
                        warn(
                            &mut warnings,
                            &settings_path,
                            format!(
                                "ignoring editor_font_size {value}: use {}..={}",
                                Settings::EDITOR_FONT_SIZE_MIN,
                                Settings::EDITOR_FONT_SIZE_MAX
                            ),
                        );
                        None
                    }
                })
                .unwrap_or(Settings::EDITOR_FONT_SIZE_DEFAULT);
        let garden_time =
            optional_field::<String>(&settings, "garden_time", &settings_path, &mut warnings)
                .and_then(|value| {
                    let time = GardenTime::parse(&value);
                    if time.is_none() {
                        warn(
                            &mut warnings,
                            &settings_path,
                            format!(
                                "ignoring garden_time {value:?}: use auto, dawn, day, golden, dusk, night or HH:MM"
                            ),
                        );
                    }
                    time
                })
                .unwrap_or_default();
        let garden_daylight =
            optional_field::<u8>(&settings, "garden_daylight", &settings_path, &mut warnings)
                .and_then(|value| {
                    if value > 100 {
                        warn(
                            &mut warnings,
                            &settings_path,
                            format!("ignoring garden_daylight {value}: use 0 to 100"),
                        );
                    }
                    (value <= 100).then_some(value)
                })
                .unwrap_or(100);
        let keymap_path = paths.vault_file(root.as_deref(), "keymap.json");
        let raw_keymap: KeymapFile =
            load_json(&keymap_path, "keymap", &mut warnings).unwrap_or_default();
        Self {
            settings: Settings {
                vault: configured,
                theme,
                inbox,
                daily_folder,
                repos_root,
                editor_font_size,
                garden_time,
                garden_daylight,
            },
            keymap: Keymap {
                bindings: raw_keymap
                    .bindings
                    .into_iter()
                    .map(|(action, binding)| (action, binding.into_strings()))
                    .collect(),
            },
            warnings,
        }
    }
}

/// An absolute path, with a leading `~/` taken from `HOME`; anything else is None.
// shortcut: `~` needs `HOME` (Windows users write the full path), upgrade with a
// platform home lookup when a Windows user asks.
fn expand_home(value: &str) -> Option<PathBuf> {
    let path = match value.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var_os("HOME")?).join(rest),
        None => PathBuf::from(value),
    };
    path.is_absolute().then_some(path)
}

/// An inbox is one visible vault note: relative, no `..`, no dot or plumbing folder.
fn valid_inbox(value: &str) -> bool {
    Path::new(value).extension().is_some_and(|ext| ext == "md") && valid_folder(value)
}

/// A visible vault path: relative, no `..`, no dot segments, not the calendar folder.
fn valid_folder(value: &str) -> bool {
    let path = Path::new(value);
    path.components().next().is_some()
        && path.components().enumerate().all(|(index, part)| {
            matches!(part, std::path::Component::Normal(name)
                if !name.to_string_lossy().starts_with('.')
                    && (index > 0 || name != "calendar"))
        })
}

/// Log a file problem and keep it for the UI to show.
fn warn(warnings: &mut Vec<String>, path: &Path, message: String) {
    tracing::warn!(path = %path.display(), "{message}");
    warnings.push(format!("{}: {message}", path.display()));
}

/// One settings file as a JSON object; missing, unreadable or malformed is empty.
fn settings_map(path: &Path, warnings: &mut Vec<String>) -> Map<String, Value> {
    match load_value(path, "settings", warnings) {
        Some(Value::Object(map)) => map,
        Some(_) => {
            warn(
                warnings,
                path,
                "ignoring settings file: the top level must be an object".to_owned(),
            );
            Map::new()
        }
        None => Map::new(),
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

fn load_value(path: &Path, kind: &str, warnings: &mut Vec<String>) -> Option<Value> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        Err(error) => {
            let message = format!("could not read {kind} file; using built-in defaults: {error}");
            warn(warnings, path, message);
            return None;
        }
    };
    match serde_json_lenient::from_str(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            let message =
                format!("ignoring malformed {kind} file; using built-in defaults: {error}");
            warn(warnings, path, message);
            None
        }
    }
}

fn load_json<T: DeserializeOwned>(
    path: &Path,
    kind: &str,
    warnings: &mut Vec<String>,
) -> Option<T> {
    let value = load_value(path, kind, warnings)?;
    match serde_json_lenient::from_value(value) {
        Ok(value) => Some(value),
        Err(error) => {
            let message =
                format!("ignoring malformed {kind} file; using built-in defaults: {error}");
            warn(warnings, path, message);
            None
        }
    }
}

fn optional_field<T: DeserializeOwned>(
    settings: &Map<String, Value>,
    key: &str,
    path: &Path,
    warnings: &mut Vec<String>,
) -> Option<T> {
    let value = settings.get(key)?;
    match serde_json_lenient::from_value::<Option<T>>(value.clone()) {
        Ok(value) => value,
        Err(error) => {
            warn(
                warnings,
                path,
                format!("ignoring {key} {value}; using its default: {error}"),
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
                inbox: DEFAULT_INBOX.to_owned(),
                daily_folder: DEFAULT_DAILY_FOLDER.to_owned(),
                repos_root: None,
                editor_font_size: Settings::EDITOR_FONT_SIZE_DEFAULT,
                garden_time: GardenTime::Auto,
                garden_daylight: 100,
            }
        );
        assert_eq!(config.keymap.bindings["palette::OpenNotes"], ["ctrl-o"]);
        assert_eq!(
            config.keymap.bindings["note::SaveNote"],
            ["ctrl-s", "ctrl-shift-s"]
        );
    }

    #[test]
    fn garden_time_round_trips_and_cycles() {
        for text in ["auto", "dawn", "day", "golden", "dusk", "night", "07:45"] {
            assert_eq!(
                GardenTime::parse(text)
                    .map(GardenTime::as_string)
                    .as_deref(),
                Some(text)
            );
        }
        for bad in ["", "25:00", "12:60", "noon", "7"] {
            assert_eq!(GardenTime::parse(bad), None, "{bad}");
        }
        let mut time = GardenTime::Auto;
        let mut seen = Vec::new();
        for _ in 0..6 {
            time = time.next();
            seen.push(time.as_string());
        }
        assert_eq!(seen, ["dawn", "day", "golden", "dusk", "night", "auto"]);
        assert_eq!(GardenTime::At(7 * 60).next(), GardenTime::Auto);
    }

    #[test]
    fn garden_settings_load_and_bad_values_warn() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"garden_time": "golden", "garden_daylight": 40}"#,
        )
        .expect("settings");
        let config = Config::load(&paths(temp.path()));
        assert_eq!(config.settings.garden_time, GardenTime::At(18 * 60));
        assert_eq!(config.settings.garden_daylight, 40);
        assert!(config.warnings.is_empty(), "{:?}", config.warnings);

        fs::write(
            temp.path().join("settings.json"),
            r#"{"garden_time": "teatime", "garden_daylight": 400}"#,
        )
        .expect("settings");
        let config = Config::load(&paths(temp.path()));
        assert_eq!(config.settings.garden_time, GardenTime::Auto);
        assert_eq!(config.settings.garden_daylight, 100);
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);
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

        let config = Config::load(&paths(temp.path()));
        assert_eq!(config.settings, Settings::default());
        assert_eq!(config.keymap, Keymap::default());
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);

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
        assert_eq!(config.warnings.len(), 1, "{:?}", config.warnings);
        assert!(config.warnings[0].contains("futureOption"));
    }

    #[test]
    fn a_wrong_value_warns_and_keeps_the_default() {
        let temp = fixture();
        fs::write(
            temp.path().join("settings.json"),
            r#"{"theme":"Light","inbox":7}"#,
        )
        .expect("settings fixture");

        let config = Config::load(&paths(temp.path()));

        assert_eq!(config.settings.theme, Theme::Dark);
        assert_eq!(config.settings.inbox, DEFAULT_INBOX);
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);
        assert!(
            config
                .warnings
                .iter()
                .any(|w| w.contains("theme \"Light\""))
        );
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
        // The bad theme and the dormant sync fields are reported, not fatal.
        assert_eq!(config.warnings.len(), 2, "{:?}", config.warnings);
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
            .save_theme(None, Theme::Light)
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

    /// A vault root with an optional `.ksic/<name>` file per entry.
    fn vault_with(files: &[(&str, &str)]) -> TempDir {
        let vault = tempfile::tempdir().expect("temp vault");
        fs::create_dir_all(vault.path().join(".ksic")).expect("ksic dir");
        for (name, text) in files {
            fs::write(vault.path().join(".ksic").join(name), text).expect("vault file");
        }
        vault
    }

    #[test]
    fn a_vault_without_ksic_files_falls_back_to_the_config_directory() {
        let config = fixture();
        let global_settings = r#"{"theme":"light"}"#;
        let global_keymap = r#"{"palette::OpenNotes":"ctrl-o"}"#;
        fs::write(config.path().join("settings.json"), global_settings).expect("settings");
        fs::write(config.path().join("keymap.json"), global_keymap).expect("keymap");
        let vault = tempfile::tempdir().expect("temp vault");

        let loaded = Config::load_for(&paths(config.path()), Some(vault.path()));

        assert_eq!(loaded.settings.theme, Theme::Light);
        assert_eq!(loaded.keymap.bindings["palette::OpenNotes"], ["ctrl-o"]);
        assert!(loaded.warnings.is_empty());
        // Reading never creates, moves or rewrites anything.
        assert!(!vault.path().join(".ksic").exists());
        assert_eq!(
            fs::read_to_string(config.path().join("settings.json")).expect("settings"),
            global_settings
        );
        assert_eq!(
            fs::read_to_string(config.path().join("keymap.json")).expect("keymap"),
            global_keymap
        );
    }

    #[test]
    fn vault_files_win_over_the_config_directory() {
        let config = fixture();
        fs::write(
            config.path().join("settings.json"),
            r#"{"vault":"/elsewhere","theme":"light"}"#,
        )
        .expect("settings");
        fs::write(
            config.path().join("keymap.json"),
            r#"{"palette::OpenNotes":"ctrl-o"}"#,
        )
        .expect("keymap");
        let vault = vault_with(&[
            (
                "settings.json",
                r#"{"theme":"dark","inbox":"Notes/Inbox.md"}"#,
            ),
            ("keymap.json", r#"{"palette::OpenNotes":"ctrl-p"}"#),
        ]);

        let loaded = Config::load_for(&paths(config.path()), Some(vault.path()));

        assert_eq!(loaded.settings.theme, Theme::Dark);
        assert_eq!(loaded.settings.inbox, "Notes/Inbox.md");
        // `vault` is only read where it can be found before a vault is open.
        assert_eq!(loaded.settings.vault, Some(PathBuf::from("/elsewhere")));
        assert_eq!(loaded.keymap.bindings["palette::OpenNotes"], ["ctrl-p"]);
    }

    #[test]
    fn the_configured_vault_supplies_its_own_ksic_files() {
        let vault = vault_with(&[("settings.json", r#"{"inbox":"Capture.md"}"#)]);
        let config = fixture();
        fs::write(
            config.path().join("settings.json"),
            format!(r#"{{"vault":{:?}}}"#, vault.path().to_str().expect("utf-8")),
        )
        .expect("settings");

        let loaded = Config::load(&paths(config.path()));

        assert_eq!(loaded.settings.inbox, "Capture.md");
    }

    #[test]
    fn an_unreadable_vault_file_keeps_defaults_warns_and_is_never_overwritten() {
        let config = fixture();
        fs::write(config.path().join("settings.json"), r#"{"theme":"light"}"#).expect("settings");
        fs::write(
            config.path().join("keymap.json"),
            r#"{"palette::OpenNotes":"ctrl-o"}"#,
        )
        .expect("keymap");
        let broken_settings = r#"{"theme": "light", "#;
        let broken_keymap = r#"{"palette::OpenNotes": 42}"#;
        let vault = vault_with(&[
            ("settings.json", broken_settings),
            ("keymap.json", broken_keymap),
        ]);

        let loaded = Config::load_for(&paths(config.path()), Some(vault.path()));

        // Defaults, not the config directory's files behind the broken ones.
        assert_eq!(loaded.settings.theme, Theme::Dark);
        assert_eq!(loaded.settings.inbox, DEFAULT_INBOX);
        assert!(loaded.keymap.bindings.is_empty());
        assert_eq!(loaded.warnings.len(), 2, "{:?}", loaded.warnings);
        assert!(loaded.warnings.iter().all(|w| w.contains(".ksic")));

        // A save refuses instead of replacing the file the user must fix.
        assert!(matches!(
            paths(config.path()).save_theme(Some(vault.path()), Theme::Light),
            Err(SaveSettingsError::NotAnObject)
        ));
        let ksic = vault.path().join(".ksic");
        assert_eq!(
            fs::read_to_string(ksic.join("settings.json")).expect("settings"),
            broken_settings
        );
        assert_eq!(
            fs::read_to_string(ksic.join("keymap.json")).expect("keymap"),
            broken_keymap
        );
    }

    #[test]
    fn save_theme_writes_the_file_in_effect() {
        let config = fixture();
        fs::write(config.path().join("settings.json"), r#"{"theme":"dark"}"#).expect("settings");
        let plain = tempfile::tempdir().expect("plain vault");
        let owned = vault_with(&[("settings.json", r#"{"inbox":"Capture.md"}"#)]);
        let paths = paths(config.path());

        // Without a vault file the old one is written, and no `.ksic/` appears.
        paths
            .save_theme(Some(plain.path()), Theme::Light)
            .expect("save to config file");
        assert_eq!(
            Config::load_for(&paths, Some(plain.path())).settings.theme,
            Theme::Light
        );
        assert!(!plain.path().join(".ksic").exists());

        // With one, that file is written and keeps its other fields.
        paths
            .save_theme(Some(owned.path()), Theme::Light)
            .expect("save to vault file");
        let loaded = Config::load_for(&paths, Some(owned.path()));
        assert_eq!(loaded.settings.theme, Theme::Light);
        assert_eq!(loaded.settings.inbox, "Capture.md");
        let global: Value = serde_json_lenient::from_str(
            &fs::read_to_string(config.path().join("settings.json")).expect("settings"),
        )
        .expect("parse");
        assert_eq!(global["theme"], "light");
    }

    #[test]
    fn daily_folder_defaults_and_refuses_unsafe_paths() {
        let config = fixture();
        let paths = paths(config.path());
        let load = |text: &str| {
            let vault = vault_with(&[("settings.json", text)]);
            Config::load_for(&paths, Some(vault.path()))
        };

        assert_eq!(load("{}").settings.daily_folder, DEFAULT_DAILY_FOLDER);
        assert_eq!(
            load(r#"{"daily_folder":"Journal/2027"}"#)
                .settings
                .daily_folder,
            "Journal/2027"
        );
        for bad in ["", "/tmp", "../x", ".ksic", "calendar"] {
            let loaded = load(&format!(r#"{{"daily_folder":{bad:?}}}"#));
            assert_eq!(
                loaded.settings.daily_folder, DEFAULT_DAILY_FOLDER,
                "{bad:?}"
            );
            assert_eq!(loaded.warnings.len(), 1, "{bad:?}");
        }
    }

    #[test]
    fn repos_root_must_be_absolute_and_expands_a_home_prefix() {
        let config = fixture();
        let paths = paths(config.path());
        let load = |text: &str| {
            let vault = vault_with(&[("settings.json", text)]);
            Config::load_for(&paths, Some(vault.path()))
        };

        let loaded = load(r#"{"repos_root":"/home/me/code"}"#);
        assert_eq!(loaded.settings.repos_root, Some("/home/me/code".into()));
        assert!(loaded.warnings.is_empty());
        assert_eq!(load("{}").settings.repos_root, None);
        let relative = load(r#"{"repos_root":"code"}"#);
        assert_eq!(relative.settings.repos_root, None);
        assert_eq!(relative.warnings.len(), 1);
        if let Some(home) = std::env::var_os("HOME") {
            assert_eq!(
                expand_home("~/code"),
                Some(PathBuf::from(home).join("code"))
            );
        }
    }

    #[test]
    fn editor_font_size_defaults_validates_and_saves_to_the_file_in_effect() {
        let config = fixture();
        let paths = paths(config.path());
        let load = |text: &str| {
            let vault = vault_with(&[("settings.json", text)]);
            Config::load_for(&paths, Some(vault.path()))
        };

        assert_eq!(
            load("{}").settings.editor_font_size,
            Settings::EDITOR_FONT_SIZE_DEFAULT
        );
        let valid = load(r#"{"editor_font_size":18}"#);
        assert_eq!(valid.settings.editor_font_size, 18);
        assert!(valid.warnings.is_empty(), "{:?}", valid.warnings);
        for bad in ["2", "99", r#""big""#] {
            let loaded = load(&format!(r#"{{"editor_font_size":{bad}}}"#));
            assert_eq!(
                loaded.settings.editor_font_size,
                Settings::EDITOR_FONT_SIZE_DEFAULT,
                "{bad}"
            );
            assert_eq!(loaded.warnings.len(), 1, "{bad}");
        }

        let owned = vault_with(&[("settings.json", r#"{"inbox":"Capture.md"}"#)]);
        paths
            .save_editor_font_size(Some(owned.path()), 18)
            .expect("save editor font size");
        let loaded = Config::load_for(&paths, Some(owned.path()));
        assert_eq!(loaded.settings.editor_font_size, 18);
        assert_eq!(loaded.settings.inbox, "Capture.md");
    }

    #[test]
    fn inbox_defaults_and_overrides_but_only_to_a_visible_vault_note() {
        let config = fixture();
        let paths = paths(config.path());
        let inbox_of = |text: &str| {
            let vault = vault_with(&[("settings.json", text)]);
            Config::load_for(&paths, Some(vault.path()))
        };

        assert_eq!(
            Config::load_for(&paths, None).settings.inbox,
            DEFAULT_INBOX,
            "no file"
        );
        assert_eq!(inbox_of("{}").settings.inbox, DEFAULT_INBOX);
        assert_eq!(inbox_of(r#"{"inbox":"Todo.md"}"#).settings.inbox, "Todo.md");
        for bad in [
            "",
            "/etc/inbox.md",
            "../inbox.md",
            "notes/inbox.txt",
            ".ksic/inbox.md",
            "calendar/inbox.md",
            "Inbox",
        ] {
            let loaded = inbox_of(&format!(r#"{{"inbox":{bad:?}}}"#));
            assert_eq!(loaded.settings.inbox, DEFAULT_INBOX, "{bad:?}");
            assert_eq!(loaded.warnings.len(), 1, "{bad:?}");
        }
        assert_eq!(
            inbox_of(r#"{"inbox":"calendar.md"}"#).settings.inbox,
            "calendar.md"
        );
    }

    #[test]
    fn a_missing_settings_file_is_created_once_and_never_overwritten() {
        let config = fixture();
        let vault = fixture();
        let paths = paths(config.path());
        let starter = "{\n  // \"theme\": \"dark\",\n}\n";

        let created = paths
            .ensure_vault_file(Some(vault.path()), "settings.json", starter)
            .expect("create");
        assert_eq!(created, vault.path().join(".ksic/settings.json"));
        assert_eq!(fs::read_to_string(&created).expect("starter"), starter);
        // The starter is a valid, empty settings file.
        let loaded = Config::load_for(&paths, Some(vault.path()));
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);

        fs::write(&created, "{\"theme\": \"light\"}").expect("edit");
        let again = paths
            .ensure_vault_file(Some(vault.path()), "settings.json", starter)
            .expect("reuse");
        assert_eq!(again, created);
        assert_eq!(
            fs::read_to_string(&created).expect("kept"),
            "{\"theme\": \"light\"}"
        );

        // Without a vault the file lands in the config directory.
        let global = paths
            .ensure_vault_file(None, "keymap.json", "{}\n")
            .expect("global");
        assert_eq!(global, config.path().join("keymap.json"));
    }

    #[test]
    fn write_atomic_replaces_whole_files_and_leaves_no_temp_file() {
        let temp = fixture();
        let target = temp.path().join("settings.json");
        fs::write(&target, "old").expect("old");

        write_atomic(&target, b"new").expect("write");

        assert_eq!(fs::read_to_string(&target).expect("read"), "new");
        let names: Vec<_> = fs::read_dir(temp.path())
            .expect("dir")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(names, ["settings.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn write_atomic_never_writes_through_a_planted_temp_name() {
        let temp = fixture();
        let target = temp.path().join("settings.json");
        let victim = temp.path().join("victim");
        fs::write(&victim, "precious").expect("victim");
        // The name the old implementation always used for this process.
        let planted = temp
            .path()
            .join(format!(".settings.json.{}.tmp", std::process::id()));
        std::os::unix::fs::symlink(&victim, &planted).expect("symlink");
        // And the first name the current one tries, which must be skipped.
        let first = temp
            .path()
            .join(format!(".settings.json.{}.0.tmp", std::process::id()));
        std::os::unix::fs::symlink(&victim, &first).expect("symlink");

        write_atomic(&target, b"new").expect("write");

        assert_eq!(fs::read_to_string(&target).expect("read"), "new");
        assert_eq!(fs::read_to_string(&victim).expect("victim"), "precious");
    }

    #[test]
    fn a_failed_atomic_write_keeps_the_target_and_cleans_up() {
        let temp = fixture();
        // A rename onto a non-empty directory fails after the temp file is written.
        let target = temp.path().join("settings.json");
        fs::create_dir(&target).expect("target dir");
        fs::write(target.join("keep"), "mine").expect("keep");

        assert!(write_atomic(&target, b"new").is_err());

        assert_eq!(
            fs::read_to_string(target.join("keep")).expect("keep"),
            "mine"
        );
        assert_eq!(fs::read_dir(temp.path()).expect("dir").count(), 1);
    }
}
