use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::RuntimeError;

/// The user's home directory, the proposed parent for a first-run vault.
pub fn home_dir() -> Option<PathBuf> {
    dirs::home_dir()
}

/// App-specific directories. Files here are app state, never vault content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    config: PathBuf,
    data: PathBuf,
    state: PathBuf,
}

impl AppPaths {
    /// Resolve from `KSIC_*_DIR` overrides, then the OS conventions.
    pub fn resolve() -> Result<Self, RuntimeError> {
        Self::resolve_with(|name| std::env::var_os(name))
    }

    fn resolve_with(lookup: impl Fn(&str) -> Option<OsString>) -> Result<Self, RuntimeError> {
        let config = resolve_dir(
            &lookup,
            "KSIC_CONFIG_DIR",
            || dirs::config_dir().map(ksic_dir),
            "config",
        )?;
        let data = resolve_dir(
            &lookup,
            "KSIC_DATA_DIR",
            || dirs::data_dir().map(ksic_dir),
            "data",
        )?;
        let state = resolve_dir(
            &lookup,
            "KSIC_STATE_DIR",
            || {
                dirs::state_dir()
                    .or_else(dirs::data_local_dir)
                    .map(ksic_dir)
            },
            "state",
        )?;
        Ok(Self::from_dirs(config, data, state))
    }

    /// Use explicit app directories. Each path is the `ksic` directory itself.
    pub fn from_dirs(config: PathBuf, data: PathBuf, state: PathBuf) -> Self {
        Self {
            config,
            data,
            state,
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config
    }

    pub fn data_dir(&self) -> &Path {
        &self.data
    }

    pub fn state_dir(&self) -> &Path {
        &self.state
    }

    pub fn log_dir(&self) -> PathBuf {
        self.state.join("logs")
    }

    /// Derived index file for a vault, kept under the data directory.
    ///
    /// One index per canonical vault root; deleting the file only loses cache.
    pub fn index_path(&self, vault_root: &Path) -> PathBuf {
        // Callers may pass a configured path with `.` or `..`; the CLI hashes the
        // canonical root, so normalize here or the two processes use different indexes.
        let vault_root =
            app_core::fs::canonicalize(vault_root).unwrap_or_else(|_| vault_root.to_path_buf());
        let key = blake3::hash(vault_root.as_os_str().as_encoded_bytes()).to_hex();
        self.data.join(format!("index-{key}.sqlite3"))
    }

    /// Whether the first-run welcome guide has been dismissed in this app state.
    /// A missing marker reads as not seen.
    pub fn welcome_seen(&self) -> bool {
        app_core::fs::read(self.state.join("welcome-seen")).is_ok()
    }

    /// Record that the welcome guide was dismissed, creating the state directory
    /// if needed. The marker is app state, never vault content.
    pub fn mark_welcome_seen(&self) -> std::io::Result<()> {
        app_core::fs::create_dir_all(&self.state)?;
        crate::config::write_atomic(&self.state.join("welcome-seen"), b"seen\n")
    }

    pub fn ensure_dirs(&self) -> Result<(), RuntimeError> {
        for (kind, dir) in [
            ("config", &self.config),
            ("data", &self.data),
            ("state", &self.state),
        ] {
            create_dir(kind, dir)?;
        }
        create_dir("log", &self.log_dir())?;
        Ok(())
    }
}

fn ksic_dir(base: PathBuf) -> PathBuf {
    base.join("ksic")
}

fn resolve_dir<F: Fn(&str) -> Option<OsString>>(
    lookup: &F,
    env_var: &'static str,
    fallback: impl FnOnce() -> Option<PathBuf>,
    kind: &'static str,
) -> Result<PathBuf, RuntimeError> {
    if let Some(value) = lookup(env_var) {
        return Ok(PathBuf::from(value));
    }
    fallback().ok_or(RuntimeError::MissingDir(kind))
}

fn create_dir(kind: &'static str, path: &Path) -> Result<(), RuntimeError> {
    app_core::fs::create_dir_all(path).map_err(|source| RuntimeError::CreateDir {
        kind,
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use app_core::fs;

    use super::*;

    #[test]
    fn explicit_dirs_are_used_verbatim() {
        let paths = AppPaths::from_dirs("/c".into(), "/d".into(), "/s".into());
        assert_eq!(paths.config_dir(), Path::new("/c"));
        assert_eq!(paths.data_dir(), Path::new("/d"));
        assert_eq!(paths.state_dir(), Path::new("/s"));
        assert_eq!(paths.log_dir(), Path::new("/s/logs"));
    }

    #[test]
    fn welcome_marker_round_trips_and_creates_the_state_directory() {
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = AppPaths::from_dirs(
            temp.path().join("config"),
            temp.path().join("data"),
            temp.path().join("state"),
        );
        assert!(!paths.welcome_seen());
        paths.mark_welcome_seen().expect("mark seen");
        assert!(paths.welcome_seen());
        assert_eq!(
            fs::read_to_string(paths.state_dir().join("welcome-seen")).expect("marker file"),
            "seen\n"
        );
    }

    #[test]
    fn env_overrides_are_used_as_app_directories() {
        let paths = AppPaths::resolve_with(|name| match name {
            "KSIC_CONFIG_DIR" => Some(OsString::from("/cfg")),
            "KSIC_DATA_DIR" => Some(OsString::from("/data")),
            "KSIC_STATE_DIR" => Some(OsString::from("/state")),
            _ => None,
        })
        .expect("paths");

        assert_eq!(paths.config_dir(), Path::new("/cfg"));
        assert_eq!(paths.data_dir(), Path::new("/data"));
        assert_eq!(paths.state_dir(), Path::new("/state"));
    }

    #[test]
    fn index_path_is_stable_and_per_vault() {
        let paths = AppPaths::from_dirs("/c".into(), "/d".into(), "/s".into());
        let one = paths.index_path(Path::new("/vaults/one"));

        assert!(one.starts_with(paths.data_dir()));
        assert_eq!(
            one.extension().and_then(|extension| extension.to_str()),
            Some("sqlite3")
        );
        assert_eq!(one, paths.index_path(Path::new("/vaults/one")));
        assert_ne!(one, paths.index_path(Path::new("/vaults/two")));
    }

    #[test]
    fn index_path_uses_the_canonical_vault_root() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path().join("vault");
        fs::create_dir_all(&root).expect("vault dir");
        let paths = AppPaths::from_dirs("/c".into(), "/d".into(), "/s".into());

        assert_eq!(
            paths.index_path(&root.join(".")),
            paths.index_path(&fs::canonicalize(&root).expect("canonical root"))
        );
    }

    #[test]
    fn ensure_dirs_creates_every_directory() {
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = AppPaths::from_dirs(
            temp.path().join("config"),
            temp.path().join("data"),
            temp.path().join("state"),
        );

        paths.ensure_dirs().expect("directories");

        assert!(paths.config_dir().is_dir());
        assert!(paths.data_dir().is_dir());
        assert!(paths.state_dir().is_dir());
        assert!(paths.log_dir().is_dir());
    }
}
