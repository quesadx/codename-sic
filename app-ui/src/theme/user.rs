//! A user's own theme files: `*.yaml` in the theme folders (see `AppPaths::theme_dirs`).

use std::path::{Path, PathBuf};

use super::scheme::{self, Scheme};

/// A theme file is a few hundred bytes; a bigger one is not a theme.
const MAX_BYTES: u64 = 64 * 1024;
// shortcut: the first 256 files of a folder, upgrade when someone keeps more themes
// than that (the picker would need to page them).
const MAX_FILES: usize = 256;

#[derive(Debug, Default)]
pub(crate) struct Loaded {
    /// In folder order, then file name; an id already taken by an earlier folder is skipped.
    pub(crate) schemes: Vec<Scheme>,
    /// One sentence per file that could not be used, naming the file.
    pub(crate) problems: Vec<String>,
}

pub(crate) fn load(dirs: &[PathBuf]) -> Loaded {
    let mut loaded = Loaded::default();
    for dir in dirs {
        // A folder that was never made is the normal case, not a problem.
        let Ok(entries) = app_core::fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| is_theme_file(path))
            .collect();
        // By name as a person reads it, so `My Theme` comes before `my-theme-2`.
        files.sort_by_cached_key(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().to_lowercase())
        });
        files.truncate(MAX_FILES);
        for path in files {
            load_file(&path, &mut loaded);
        }
    }
    loaded
}

/// The user's scheme with this id, if there is one.
pub(crate) fn find(dirs: &[PathBuf], id: &str) -> Option<Scheme> {
    load(dirs)
        .schemes
        .into_iter()
        .find(|scheme| scheme.id == id)
}

fn is_theme_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml"))
}

fn load_file(path: &Path, loaded: &mut Loaded) {
    let file = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("a theme file");
    let id = slug(
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default(),
    );
    if id.is_empty() {
        loaded.problems.push(format!("{file} has no usable name."));
        return;
    }
    if loaded.schemes.iter().any(|scheme| scheme.id == id) {
        return;
    }
    let too_big = app_core::fs::metadata(path).is_ok_and(|meta| meta.len() > MAX_BYTES);
    let text = if too_big {
        Err("is too big to be a theme.".to_owned())
    } else {
        app_core::fs::read_to_string(path).map_err(|_| "could not be read.".to_owned())
    };
    match text.and_then(|text| scheme::parse_yaml(&id, &text).map_err(|error| error.to_string())) {
        Ok(scheme) => loaded.schemes.push(scheme),
        Err(reason) => loaded.problems.push(format!("{file}: {reason}")),
    }
}

/// A file stem as a settings id: lower case, other characters folded to single dashes.
pub(crate) fn slug(stem: &str) -> String {
    let mut id = String::new();
    for ch in stem.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            id.push(ch);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    id.trim_end_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, file: &str, base: &str, background: scheme::Rgb) {
        let mut scheme = scheme::find_bundled(base).expect("bundled");
        scheme.colors[0] = background;
        app_core::fs::create_dir_all(dir).expect("dir");
        app_core::fs::write(dir.join(file), scheme::to_yaml(&scheme, "Test", "me")).expect("write");
    }

    #[test]
    fn slug_folds_a_file_stem_to_an_id() {
        assert_eq!(slug("My Theme"), "my-theme");
        assert_eq!(slug("  --Night_shift!! "), "night-shift");
        assert_eq!(slug("Rosé"), "ros");
        assert_eq!(slug("..."), "");
    }

    #[test]
    fn folders_load_in_order_and_report_what_they_skip() {
        let temp = tempfile::tempdir().expect("temp");
        let (vault, config) = (temp.path().join("vault"), temp.path().join("config"));
        write(&vault, "Mine.yaml", "nord", [16, 16, 16]);
        write(&config, "mine.yaml", "nord", [32, 32, 32]);
        write(&config, "other.yml", "gruvbox-dark-hard", [48, 48, 48]);
        app_core::fs::write(config.join("broken.yaml"), "base00: \"#101010\"\n").expect("broken");
        app_core::fs::write(config.join("notes.txt"), "not a theme").expect("txt");

        let loaded = load(&[vault.clone(), config.clone(), temp.path().join("absent")]);
        let ids: Vec<_> = loaded.schemes.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["mine", "other"]);
        // The vault's copy of `mine` wins over the config folder's.
        assert_eq!(scheme::hex(loaded.schemes[0].colors[0]), "101010");
        assert_eq!(loaded.problems, ["broken.yaml: base01 is missing."]);
        assert!(find(&[vault, config], "other").is_some());
    }
}
