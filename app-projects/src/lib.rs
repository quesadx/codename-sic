//! Projects: a vault folder listed in `.ksic/projects.json` or holding a `.git`.
//!
//! The registry is the only thing ksic writes about a project, and never inside the
//! project's folder, so a repository stays `git status` clean (D-0046). Notes and the
//! folder stay the source of truth; this crate reads the registry and the vault walk.
// Tests run on the desktop only; D-0058 limits apply to code the web build runs.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use app_core::index::{Index, IndexError};
use app_core::vault::{Vault, VaultError};
use serde::{Deserialize, Serialize};

const REGISTRY_FILE: &str = "projects.json";

/// A project: a registry entry, a detected repository, or both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderProject {
    /// Vault-relative folder path: the identity. Never empty; the vault root is not a
    /// project, so a vault that is itself a repository does not swallow every note.
    pub folder: String,
    /// The entry's `name`, else the folder name.
    pub title: String,
    pub description: Option<String>,
    /// The entry's `repo` verbatim, else the folder itself when it holds a `.git`.
    pub repo: Option<String>,
    /// The folder holds a `.git`. Such a project never gets a task file from ksic.
    pub is_repo: bool,
    /// A registry entry whose folder is gone; kept until the user removes it.
    pub missing: bool,
    /// Every indexed `.md` under the folder, sorted.
    pub notes: Vec<String>,
    /// The last notes edited under the folder, newest first.
    pub recent: Vec<String>,
    /// When the newest of them was edited.
    pub last_activity: Option<SystemTime>,
}

/// How many recent notes a project keeps.
const RECENT: usize = 8;

/// One `projects.json` entry; only `path` is required.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Suppresses a detected repository from the Projects view.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Keys ksic does not know, kept so a hand-added key survives a save.
    #[serde(flatten)]
    pub extra: serde_json_lenient::Map<String, serde_json_lenient::Value>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The `.ksic/projects.json` registry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registry {
    #[serde(default)]
    pub projects: Vec<Entry>,
    /// Keys ksic does not know, kept so a hand-added key survives a save.
    #[serde(flatten)]
    pub extra: serde_json_lenient::Map<String, serde_json_lenient::Value>,
}

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("could not read .ksic/projects.json: {0}")]
    Read(#[from] std::io::Error),
    #[error(
        "could not parse .ksic/projects.json: {0}; fix or delete it, ksic will not overwrite it"
    )]
    Parse(String),
}

impl Registry {
    /// A missing file is an empty registry. An unreadable one is an error and must
    /// not be saved over: the caller keeps the user's file as it is.
    pub fn load(root: &Path) -> Result<Self, RegistryError> {
        let path = app_runtime::workspace::ksic_dir(root).join(REGISTRY_FILE);
        match app_core::fs::read_to_string(&path) {
            Ok(text) => serde_json_lenient::from_str::<Self>(&text)
                .map(Self::validated)
                .map_err(|error| RegistryError::Parse(error.to_string())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    /// Normalize usable paths. An entry whose path is empty, absolute or climbs out
    /// with `..` stays in the file as written, so a save never drops a hand edit
    /// (D-0048); [`usable`] keeps it out of the project list.
    fn validated(mut self) -> Self {
        for entry in &mut self.projects {
            match usable(&entry.path) {
                Some(path) => entry.path = path,
                None => {
                    tracing::warn!(path = %entry.path, "ignoring a projects.json entry with an invalid path")
                }
            }
        }
        self
    }

    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        let text = serde_json_lenient::to_string_pretty(self)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        app_runtime::workspace::write_ksic_file(root, REGISTRY_FILE, text.as_bytes())
    }

    fn entry_mut(&mut self, folder: &str) -> &mut Entry {
        let index = self
            .projects
            .iter()
            .position(|entry| entry.path == folder)
            .unwrap_or_else(|| {
                self.projects.push(Entry {
                    path: folder.to_owned(),
                    ..Entry::default()
                });
                self.projects.len() - 1
            });
        &mut self.projects[index]
    }

    /// Point every entry at or under `from` at `to`; true when any changed.
    fn retarget(&mut self, from: &str, to: &str) -> bool {
        let moved = |path: &str| {
            path.strip_prefix(from)
                .filter(|rest| rest.is_empty() || rest.starts_with('/'))
                .map(|rest| format!("{to}{rest}"))
        };
        let mut changed = false;
        for entry in &mut self.projects {
            if let Some(path) = moved(&entry.path) {
                entry.path = path;
                changed = true;
            }
            // A repository inside the vault is linked by its vault-relative path.
            if let Some(repo) = entry.repo.as_deref().and_then(moved) {
                entry.repo = Some(repo);
                changed = true;
            }
        }
        changed
    }
}

/// Run `change` on the stored registry and save it when it reports a change.
fn update(root: &Path, change: impl FnOnce(&mut Registry) -> bool) -> Result<bool, RegistryError> {
    let mut registry = Registry::load(root)?;
    let changed = change(&mut registry);
    if changed {
        registry.save(root)?;
    }
    Ok(changed)
}

/// Follow a folder rename or move in the registry; the link-rewrite pass calls this.
pub fn retarget(root: &Path, from: &str, to: &str) -> Result<bool, RegistryError> {
    update(root, |registry| registry.retarget(from, to))
}

/// Set or clear a project's `description`, adding an entry for a detected repository.
pub fn set_description(
    root: &Path,
    folder: &str,
    description: Option<&str>,
) -> Result<(), RegistryError> {
    let description = description.map(str::trim).filter(|text| !text.is_empty());
    update(root, |registry| {
        registry.entry_mut(folder).description = description.map(str::to_owned);
        true
    })
    .map(drop)
}

/// Set or clear a project's linked `repo`.
pub fn set_repo(root: &Path, folder: &str, repo: Option<&str>) -> Result<(), RegistryError> {
    update(root, |registry| {
        registry.entry_mut(folder).repo = repo.map(str::to_owned);
        true
    })
    .map(drop)
}

/// "Remove project": the entry goes, the folder never does. A repository would be
/// detected again, so it is hidden instead.
pub fn remove(root: &Path, folder: &str) -> Result<(), RegistryError> {
    update(root, |registry| {
        if app_core::fs::path_exists(root.join(folder).join(".git")) {
            registry.entry_mut(folder).hidden = true;
        } else {
            registry.projects.retain(|entry| entry.path != folder);
        }
        true
    })
    .map(drop)
}

/// Why a project could not be added.
#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error(transparent)]
    Registry(#[from] RegistryError),
    #[error("{0} is already a project")]
    Exists(String),
    #[error("{0} is not a folder in the vault")]
    NotFound(String),
    #[error("use a folder name without empty or dot-prefixed segments")]
    InvalidName,
}

/// "New project": create the folder chain and register it. No file goes in the folder.
pub fn create(vault: &Vault, folder: &str) -> Result<String, CreateError> {
    let folder = normalize_folder(folder)?;
    let existed = app_core::fs::is_dir(vault.root().join(&folder));
    let mut prefix = String::new();
    for part in folder.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(part);
        match vault.create_folder(&prefix) {
            Ok(()) | Err(VaultError::AlreadyExists(_)) => {}
            Err(error) => return Err(error.into()),
        }
    }
    match register(vault, &folder) {
        // A missing project's folder just came back, so its entry is current again.
        Err(CreateError::Exists(_)) if !existed => Ok(folder),
        result => result,
    }
}

/// "Use folder as project": register an existing folder. A repository or a listed
/// folder is already a project; a hidden one comes back.
pub fn register(vault: &Vault, folder: &str) -> Result<String, CreateError> {
    let folder = normalize_folder(folder)?;
    let root = vault.root();
    if !app_core::fs::is_dir(root.join(&folder)) {
        return Err(CreateError::NotFound(folder));
    }
    // A repository inside another one is not detected, so it needs an entry.
    let nested = folder
        .match_indices('/')
        .any(|(end, _)| app_core::fs::path_exists(root.join(&folder[..end]).join(".git")));
    let is_repo = !nested && app_core::fs::path_exists(root.join(&folder).join(".git"));
    let added = update(root, |registry| {
        match registry
            .projects
            .iter_mut()
            .find(|entry| entry.path == folder)
        {
            Some(entry) if entry.hidden => entry.hidden = false,
            Some(_) => return false,
            None if is_repo => return false,
            None => registry.entry_mut(&folder).hidden = false,
        }
        true
    })?;
    if added {
        Ok(folder)
    } else {
        Err(CreateError::Exists(folder))
    }
}

/// The vault folder a registry path names, or `None` when it cannot be one.
fn usable(path: &str) -> Option<String> {
    // `normalize_folder` trims edge slashes, which would quietly turn the absolute
    // `/etc` into the vault folder `etc`.
    if path.trim_start().starts_with('/') {
        return None;
    }
    normalize_folder(path).ok()
}

fn normalize_folder(folder: &str) -> Result<String, CreateError> {
    let folder = folder.trim().trim_matches('/');
    if folder.is_empty()
        || folder.contains('\\')
        || folder
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == ".." || part.starts_with('.'))
    {
        return Err(CreateError::InvalidName);
    }
    Ok(folder.to_owned())
}

/// Projects found in a vault, plus the registry warning when it could not be read.
#[derive(Debug, Default)]
pub struct ProjectList {
    /// Sorted by title (case-insensitive) then folder.
    pub folders: Vec<FolderProject>,
    pub warning: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error(transparent)]
    Index(#[from] IndexError),
    #[error(transparent)]
    Vault(#[from] VaultError),
}

/// The projects without the note lists: the registry plus the repositories the vault
/// walk found. The tree uses this for its marks and its folder menu.
pub fn discover(vault: &Vault, repos: &[String]) -> Vec<FolderProject> {
    let registry = Registry::load(vault.root()).unwrap_or_default();
    project_list(vault, &registry, repos, &[]).folders
}

/// Load the projects: registry entries plus every repository, a repository's own
/// nested `.git` folders excluded. An unreadable registry still lists the repositories
/// and carries a warning.
pub fn load(vault: &Vault, index: &Index) -> Result<ProjectList, LoadError> {
    let paths = index.note_paths()?;
    let repos = vault.list_entries()?.repos;
    let (registry, warning) = match Registry::load(vault.root()) {
        Ok(registry) => (registry, None),
        Err(error) => (Registry::default(), Some(error.to_string())),
    };
    let mut list = project_list(vault, &registry, &repos, &paths);
    list.warning = warning;
    Ok(list)
}

fn project_list(
    vault: &Vault,
    registry: &Registry,
    repos: &[String],
    paths: &[String],
) -> ProjectList {
    let hidden = |folder: &str| {
        registry
            .projects
            .iter()
            .any(|entry| entry.hidden && entry.path == folder)
    };
    let mut folders: Vec<FolderProject> = Vec::new();
    let mut detected: Vec<&str> = Vec::new();
    // Shallow first, so a repository inside another repository is not a project.
    let mut sorted: Vec<&String> = repos.iter().collect();
    sorted.sort_by_key(|repo| repo.matches('/').count());
    for repo in sorted {
        if detected.iter().any(|outer| is_under(repo, outer)) {
            continue;
        }
        detected.push(repo);
    }
    for folder in &detected {
        if !hidden(folder) && !registry.projects.iter().any(|entry| entry.path == *folder) {
            folders.push(project(
                vault,
                &Entry {
                    path: (*folder).to_owned(),
                    ..Entry::default()
                },
                true,
                paths,
            ));
        }
    }
    for entry in registry
        .projects
        .iter()
        .filter(|entry| !entry.hidden && usable(&entry.path).as_ref() == Some(&entry.path))
    {
        let is_repo = app_core::fs::path_exists(vault.root().join(&entry.path).join(".git"));
        folders.push(project(vault, entry, is_repo, paths));
    }
    folders.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.folder.cmp(&b.folder))
    });
    folders.dedup_by(|a, b| a.folder == b.folder);
    ProjectList {
        folders,
        warning: None,
    }
}

fn project(vault: &Vault, entry: &Entry, is_repo: bool, paths: &[String]) -> FolderProject {
    let name = entry
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty());
    FolderProject {
        folder: entry.path.clone(),
        title: name.map_or_else(
            || {
                entry
                    .path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&entry.path)
                    .to_owned()
            },
            str::to_owned,
        ),
        description: entry.description.clone(),
        repo: entry
            .repo
            .clone()
            .or_else(|| is_repo.then(|| entry.path.clone())),
        is_repo,
        missing: !app_core::fs::is_dir(vault.root().join(&entry.path)),
        recent: Vec::new(),
        last_activity: None,
        notes: notes_under(paths, &entry.path),
    }
    .with_activity(vault)
}

impl FolderProject {
    /// Stat the notes once to find the newest. Runs in the background load; the tree's
    /// discovery passes no notes, so it never stats.
    // shortcut: one stat per note per load, upgrade to the index's mtimes when a
    // vault with huge repositories makes the load slow.
    fn with_activity(mut self, vault: &Vault) -> Self {
        let mut stamped: Vec<(SystemTime, &String)> = self
            .notes
            .iter()
            .filter_map(|path| {
                let modified = app_core::fs::metadata(vault.root().join(path))
                    .ok()?
                    .modified()
                    .ok()?;
                Some((modified, path))
            })
            .collect();
        stamped.sort_by(|a, b| b.cmp(a));
        stamped.truncate(RECENT);
        self.last_activity = stamped.first().map(|(when, _)| *when);
        self.recent = stamped.into_iter().map(|(_, path)| path.clone()).collect();
        self
    }
}

/// True when `path` is strictly below `folder`.
fn is_under(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn notes_under(paths: &[String], folder: &str) -> Vec<String> {
    paths
        .iter()
        .filter(|path| is_under(path, folder))
        .cloned()
        .collect()
}

/// Git repositories one level below `root`: direct child folders that hold `.git`,
/// sorted by name. A missing or unreadable folder is an empty list.
// shortcut: one level only, upgrade when repos are kept in nested groups.
pub fn scan_repos(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = app_core::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut repos: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| app_core::fs::path_exists(path.join(".git")))
        .collect();
    repos.sort();
    repos
}

/// The form a picked repository path is stored in.
///
/// A path inside the vault is relative to the vault root using `/` separators; any
/// other path stays absolute. The vault root itself is `.` so the empty value does
/// not read as "no repository".
pub fn repo_value(vault_root: &Path, path: &Path) -> String {
    let Ok(relative) = path.strip_prefix(vault_root) else {
        return path.to_string_lossy().into_owned();
    };
    let parts: Vec<String> = relative
        .components()
        .filter_map(|component| match component {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// Resolve a project's `repos:` entry against the vault root.
///
/// Absolute entries are kept; relative entries are joined to the vault. An empty
/// entry returns `None`.
pub fn repo_path(vault_root: &Path, declared: &str) -> Option<PathBuf> {
    let declared = declared.trim();
    if declared.is_empty() {
        return None;
    }
    let path = Path::new(declared);
    Some(if path.is_absolute() {
        path.to_owned()
    } else {
        vault_root.join(path)
    })
}

#[cfg(test)]
mod tests {
    use app_core::fs;

    use app_core::vault::Vault;
    use proptest::prelude::*;
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn scan_repos_lists_direct_children_with_git_sorted() {
        let directory = tempdir().expect("temp dir");
        for path in ["b/.git", "a/.git", "plain/src", "a/nested/.git"] {
            fs::create_dir_all(directory.path().join(path)).expect("dir");
        }
        let names: Vec<_> = scan_repos(directory.path())
            .iter()
            .map(|path| {
                path.file_name()
                    .expect("name")
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, ["a", "b"]);
        assert!(scan_repos(&directory.path().join("missing")).is_empty());
    }

    /// Write the files, open the vault and build its in-memory index.
    fn indexed(files: &[(&str, &str)]) -> (tempfile::TempDir, Vault, Index) {
        let directory = tempdir().expect("temp dir");
        for (path, text) in files {
            let full = directory.path().join(path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("parent");
            }
            fs::write(full, text).expect("write");
        }
        let vault = Vault::open(directory.path()).expect("vault");
        let mut index = Index::open_in_memory().expect("index");
        index.rebuild(&vault).expect("rebuild");
        (directory, vault, index)
    }

    fn folders(list: &ProjectList) -> Vec<&str> {
        list.folders.iter().map(|p| p.folder.as_str()).collect()
    }

    #[test]
    fn unknown_keys_survive_a_load_and_save() {
        let (directory, _vault, _index) = indexed(&[("a.md", "# A\n")]);
        let root = directory.path();
        fs::create_dir_all(root.join(".ksic")).expect("dir");
        fs::write(
            root.join(".ksic/projects.json"),
            r#"{"owner": "me", "projects": [{"path": "code", "color": "red"}]}"#,
        )
        .expect("write");

        let registry = Registry::load(root).expect("load");
        registry.save(root).expect("save");

        let text = fs::read_to_string(root.join(".ksic/projects.json")).expect("file");
        assert!(text.contains("\"owner\""), "{text}");
        assert!(text.contains("\"color\""), "{text}");
    }

    #[test]
    fn entries_with_unsafe_paths_are_skipped_and_kept() {
        let (directory, _vault, _index) = indexed(&[("a.md", "# A\n")]);
        let root = directory.path();
        fs::create_dir_all(root.join(".ksic")).expect("dir");
        fs::write(
            root.join(".ksic/projects.json"),
            r#"{"projects": [
                {"path": "/etc"}, {"path": "../outside"}, {"path": "a/../../b"},
                {"path": ""}, {"path": "good/"}
            ]}"#,
        )
        .expect("write");

        let (vault, index) = (
            Vault::open(root).expect("vault"),
            Index::open_in_memory().expect("index"),
        );
        fs::create_dir_all(root.join("good")).expect("good");
        assert_eq!(folders(&load(&vault, &index).expect("load")), ["good"]);

        // A save keeps the entries ksic skips, as the user wrote them.
        set_description(root, "good", Some("Kept")).expect("save");
        let paths: Vec<_> = Registry::load(root)
            .expect("load")
            .projects
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        assert_eq!(paths, ["/etc", "../outside", "a/../../b", "", "good"]);
    }

    #[test]
    fn registry_round_trips_and_a_missing_file_is_empty() {
        let (directory, _vault, _index) = indexed(&[("a.md", "# A\n")]);
        let root = directory.path();
        assert_eq!(Registry::load(root).expect("empty"), Registry::default());

        let registry = Registry {
            projects: vec![
                Entry {
                    path: "Projects/thesis".to_owned(),
                    description: Some("Final-year thesis".to_owned()),
                    ..Entry::default()
                },
                Entry {
                    path: "Archive/old".to_owned(),
                    hidden: true,
                    ..Entry::default()
                },
            ],
            ..Registry::default()
        };
        registry.save(root).expect("save");
        assert_eq!(Registry::load(root).expect("load"), registry);
        let text = fs::read_to_string(root.join(".ksic/projects.json")).expect("file");
        assert!(!text.contains("name"), "unset keys are not written: {text}");
        assert_eq!(
            fs::read_to_string(root.join(".ksic/.gitignore")).expect("ignore"),
            "workspace.json\n",
            "the registry is durable and must not be ignored"
        );
    }

    #[test]
    fn an_unreadable_registry_is_never_overwritten() {
        let (directory, vault, index) =
            indexed(&[("repo/.git/HEAD", "ref\n"), ("repo/n.md", "# N\n")]);
        let root = directory.path();
        fs::create_dir_all(root.join(".ksic")).expect("dir");
        fs::write(root.join(".ksic/projects.json"), "{ projects: [oops").expect("write");

        let list = load(&vault, &index).expect("load");
        assert_eq!(folders(&list), ["repo"], "repositories still list");
        assert!(list.warning.expect("warning").contains("projects.json"));

        assert!(set_description(root, "repo", Some("x")).is_err());
        assert!(retarget(root, "repo", "other").is_err());
        assert_eq!(
            fs::read_to_string(root.join(".ksic/projects.json")).expect("kept"),
            "{ projects: [oops"
        );
    }

    #[test]
    fn hand_edited_registry_with_comments_and_trailing_commas_loads() {
        let (directory, _vault, _index) = indexed(&[("a.md", "# A\n")]);
        fs::create_dir_all(directory.path().join(".ksic")).expect("dir");
        fs::write(
            directory.path().join(".ksic/projects.json"),
            "{ // mine\n \"projects\": [ { \"path\": \"a\", }, ], }",
        )
        .expect("write");
        assert_eq!(
            Registry::load(directory.path())
                .expect("load")
                .projects
                .len(),
            1
        );
    }

    #[test]
    fn a_folder_is_a_project_when_listed_or_a_repo_and_discovery_stops_at_a_repo() {
        let (_directory, vault, index) = indexed(&[
            ("Projects/thesis/ch1.md", "# Ch1\n"),
            ("Projects/plain/a.md", "# A\n"),
            ("code/app/.git/HEAD", "ref\n"),
            ("code/app/docs/design.md", "# Design\n"),
            ("code/app/vendor/lib/.git/HEAD", "ref\n"),
            ("hidden/.git/HEAD", "ref\n"),
        ]);
        let registry = Registry {
            projects: vec![
                Entry {
                    path: "Projects/thesis".to_owned(),
                    name: Some("Thesis".to_owned()),
                    ..Entry::default()
                },
                Entry {
                    path: "hidden".to_owned(),
                    hidden: true,
                    ..Entry::default()
                },
            ],
            ..Registry::default()
        };
        let repos = vec![
            "code/app".to_owned(),
            "code/app/vendor/lib".to_owned(),
            "hidden".to_owned(),
        ];
        let paths = index.note_paths().expect("paths");
        let list = project_list(&vault, &registry, &repos, &paths);

        assert_eq!(folders(&list), ["code/app", "Projects/thesis"]);
        let app = &list.folders[0];
        assert!(app.is_repo && !app.missing);
        assert_eq!(
            app.repo.as_deref(),
            Some("code/app"),
            "a repo is its own repo"
        );
        assert_eq!(
            app.notes,
            ["code/app/docs/design.md"],
            "the note walk descends"
        );
        assert_eq!(list.folders[1].title, "Thesis");
        assert!(!list.folders[1].is_repo);
    }

    #[test]
    fn the_vault_root_is_never_a_project_and_a_marker_note_means_nothing() {
        let (directory, vault, index) = indexed(&[
            (".git/HEAD", "ref\n"),
            ("_project.md", "# Root\n"),
            ("Old/_project.md", "---\nrepo: ../x\n---\n"),
        ]);
        let list = load(&vault, &index).expect("load");
        assert!(list.folders.is_empty(), "{:?}", list.folders);
        assert!(directory.path().join("Old/_project.md").is_file());
    }

    #[test]
    fn create_and_register_write_only_the_registry() {
        let (directory, vault, _index) = indexed(&[("notes/existing.md", "# E\n")]);
        let root = directory.path();

        assert_eq!(
            create(&vault, "Projects/alpha").expect("create"),
            "Projects/alpha"
        );
        assert!(root.join("Projects/alpha").is_dir());
        assert_eq!(
            fs::read_dir(root.join("Projects/alpha"))
                .expect("dir")
                .count(),
            0,
            "no marker or any file in the folder"
        );
        assert_eq!(register(&vault, "notes").expect("register"), "notes");
        assert!(matches!(
            register(&vault, "notes"),
            Err(CreateError::Exists(_))
        ));
        assert!(matches!(
            register(&vault, "nope"),
            Err(CreateError::NotFound(_))
        ));
        for invalid in ["", "/", "a//b", ".hidden", "../escape"] {
            assert!(
                matches!(create(&vault, invalid), Err(CreateError::InvalidName)),
                "{invalid:?} should be refused"
            );
        }
        let paths: Vec<_> = Registry::load(root)
            .expect("load")
            .projects
            .into_iter()
            .map(|e| e.path)
            .collect();
        assert_eq!(paths, ["Projects/alpha", "notes"]);
    }

    #[test]
    fn a_repository_is_already_a_project_and_remove_hides_it() {
        let (directory, vault, _index) = indexed(&[("code/.git/HEAD", "ref\n")]);
        let root = directory.path();
        assert!(matches!(
            register(&vault, "code"),
            Err(CreateError::Exists(_))
        ));

        remove(root, "code").expect("remove");
        let list = load(&vault, &Index::open_in_memory().expect("index")).expect("load");
        assert!(list.folders.is_empty());
        assert!(root.join("code/.git/HEAD").is_file(), "the folder stays");

        assert_eq!(register(&vault, "code").expect("unhide"), "code");
        let list = load(&vault, &Index::open_in_memory().expect("index")).expect("load");
        assert_eq!(folders(&list), ["code"]);
    }

    #[test]
    fn a_repository_inside_a_repository_can_be_added() {
        let (_directory, vault, _index) = indexed(&[
            ("code/app/.git/HEAD", "ref\n"),
            ("code/app/vendor/lib/.git/HEAD", "ref\n"),
        ]);
        assert!(matches!(
            register(&vault, "code/app"),
            Err(CreateError::Exists(_))
        ));
        assert_eq!(
            register(&vault, "code/app/vendor/lib").expect("nested"),
            "code/app/vendor/lib"
        );
        let list = load(&vault, &Index::open_in_memory().expect("index")).expect("load");
        assert_eq!(folders(&list), ["code/app", "code/app/vendor/lib"]);
    }

    #[test]
    fn remove_drops_the_entry_and_never_the_folder() {
        let (directory, vault, _index) = indexed(&[("p/a.md", "# A\n")]);
        let root = directory.path();
        register(&vault, "p").expect("register");
        remove(root, "p").expect("remove");
        assert!(Registry::load(root).expect("load").projects.is_empty());
        assert!(root.join("p/a.md").is_file());
    }

    #[test]
    fn retarget_follows_a_rename_for_the_folder_and_what_is_under_it() {
        let (directory, vault, _index) = indexed(&[
            ("Uni/a/n.md", "# N\n"),
            ("Uni/b/n.md", "# N\n"),
            ("Unix/n.md", "# N\n"),
        ]);
        let root = directory.path();
        for folder in ["Uni/a", "Uni/b", "Unix"] {
            register(&vault, folder).expect("register");
        }
        assert!(retarget(root, "Uni", "School").expect("retarget"));
        let paths: Vec<_> = Registry::load(root)
            .expect("load")
            .projects
            .into_iter()
            .map(|e| e.path)
            .collect();
        assert_eq!(
            paths,
            ["School/a", "School/b", "Unix"],
            "a sibling prefix is not a child"
        );
        assert!(!retarget(root, "Nothing", "Else").expect("no change"));
    }

    #[test]
    fn retarget_follows_a_linked_repository_inside_the_vault() {
        let (directory, vault, _index) = indexed(&[(
            "Course/n.md",
            "# N
",
        )]);
        let root = directory.path();
        register(&vault, "Course").expect("register");
        set_repo(root, "Course", Some("code/algo")).expect("link");
        assert!(retarget(root, "code", "src").expect("retarget"));
        let entry = &Registry::load(root).expect("load").projects[0];
        assert_eq!(entry.repo.as_deref(), Some("src/algo"));
    }

    #[test]
    fn new_project_brings_a_missing_one_back() {
        let (directory, vault, _index) = indexed(&[("a.md", "# A\n")]);
        create(&vault, "Projects/foo").expect("create");
        fs::remove_dir(directory.path().join("Projects/foo")).expect("delete outside");
        assert_eq!(
            create(&vault, "Projects/foo").expect("again"),
            "Projects/foo"
        );
        assert!(directory.path().join("Projects/foo").is_dir());
        assert!(matches!(
            create(&vault, "Projects/foo"),
            Err(CreateError::Exists(_))
        ));
    }

    #[test]
    fn recent_notes_are_the_newest_first_and_capped() {
        let files: Vec<(String, String)> = (0..10)
            .map(|n| (format!("p/n{n}.md"), format!("# {n}\n")))
            .collect();
        let refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        let (directory, vault, index) = indexed(&refs);
        let old = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000);
        let newest = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(9_000);
        for n in 0..10 {
            let file = fs::File::options()
                .write(true)
                .open(directory.path().join(format!("p/n{n}.md")))
                .expect("open");
            file.set_modified(if n == 3 {
                newest
            } else {
                old + std::time::Duration::from_secs(n)
            })
            .expect("mtime");
        }
        register(&vault, "p").expect("register");
        let list = load(&vault, &index).expect("load");
        let project = &list.folders[0];
        assert_eq!(project.recent.len(), RECENT);
        assert_eq!(project.recent[0], "p/n3.md");
        assert_eq!(project.last_activity, Some(newest));
    }

    #[test]
    fn a_gone_folder_is_missing_not_pruned() {
        let (directory, vault, index) = indexed(&[("p/a.md", "# A\n")]);
        register(&vault, "p").expect("register");
        fs::remove_dir_all(directory.path().join("p")).expect("remove folder");
        let list = load(&vault, &index).expect("load");
        assert_eq!(folders(&list), ["p"]);
        assert!(list.folders[0].missing);
    }

    #[test]
    fn description_and_repo_edit_the_registry_and_clear_cleanly() {
        let (directory, vault, _index) = indexed(&[("code/.git/HEAD", "ref\n")]);
        let root = directory.path();
        set_description(root, "code", Some("  Compiler  ")).expect("describe");
        set_repo(root, "code", Some("../elsewhere")).expect("repo");
        let entry = Registry::load(root).expect("load").projects.remove(0);
        assert_eq!(entry.description.as_deref(), Some("Compiler"));
        assert_eq!(entry.repo.as_deref(), Some("../elsewhere"));

        set_description(root, "code", Some("  ")).expect("clear");
        set_repo(root, "code", None).expect("clear");
        let entry = Registry::load(root).expect("load").projects.remove(0);
        assert_eq!((entry.description, entry.repo), (None, None));
        assert!(vault.root().join("code/.git/HEAD").is_file());
    }

    #[test]
    fn repo_paths_resolve_against_the_vault_root() {
        let root = Path::new("/vault");
        assert_eq!(
            repo_path(root, "code/sic"),
            Some(PathBuf::from("/vault/code/sic"))
        );
        assert_eq!(repo_path(root, "/opt/sic"), Some(PathBuf::from("/opt/sic")));
        assert_eq!(repo_path(root, "  "), None);
    }

    #[test]
    fn picked_repo_paths_store_relative_inside_the_vault() {
        let root = Path::new("/vault");
        assert_eq!(repo_value(root, Path::new("/vault/code/sic")), "code/sic");
        assert_eq!(repo_value(root, Path::new("/vault")), ".");
        assert_eq!(repo_value(root, Path::new("/opt/sic")), "/opt/sic");
    }

    proptest! {
        #[test]
        fn arbitrary_registry_text_never_panics(text in any::<String>()) {
            let _ = serde_json_lenient::from_str::<Registry>(&text);
        }

        #[test]
        fn retarget_keeps_every_entry(from in "[a-c/]{1,6}", to in "[a-c/]{1,6}", paths in proptest::collection::vec("[a-c/]{1,8}", 0..6)) {
            let mut registry = Registry {
                projects: paths.iter().map(|path| Entry { path: path.clone(), ..Entry::default() }).collect(),
                ..Registry::default()
            };
            registry.retarget(&from, &to);
            prop_assert_eq!(registry.projects.len(), paths.len());
        }
    }
}
