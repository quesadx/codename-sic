//! Where the Garden's beds stand: `<vault>/.ksic/garden.json`.
//!
//! Durable, unlike `workspace.json`: it is not git-ignored, so a hand-arranged garden
//! travels with the vault. A bed is its folder's path and the tile cell of its top
//! corner, `[u, v]` along its columns and rows. A missing or malformed file is an
//! unarranged garden, and the UI places every bed itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use app_core::fs;
use serde::{Deserialize, Serialize};

/// A bed's top-corner cell in tile units.
pub type Cell = (i32, i32);

#[derive(Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    beds: BTreeMap<String, Cell>,
}

pub fn path(root: &Path) -> PathBuf {
    crate::workspace::ksic_dir(root).join("garden.json")
}

/// The saved cells by folder; empty when there is no usable file.
pub fn load(root: &Path) -> BTreeMap<String, Cell> {
    let path = path(root);
    match fs::read_to_string(&path) {
        Ok(text) => match serde_json_lenient::from_str::<File>(&text) {
            Ok(file) => file.beds,
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "could not parse garden layout");
                BTreeMap::new()
            }
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "could not read garden layout");
            BTreeMap::new()
        }
    }
}

/// Write the cells atomically, creating `.ksic` on first use.
pub fn save(root: &Path, beds: &BTreeMap<String, Cell>) -> std::io::Result<()> {
    let text = serde_json_lenient::to_string_pretty(&File { beds: beds.clone() })
        .map_err(|error| std::io::Error::other(error.to_string()))?;
    crate::workspace::write_ksic_file(root, "garden.json", text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_falls_back_to_unarranged() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        assert!(load(root).is_empty());

        let beds = BTreeMap::from([
            ("".to_owned(), (0, 0)),
            ("Projects/Sic".to_owned(), (-3, 7)),
        ]);
        save(root, &beds).expect("save");
        assert_eq!(load(root), beds);

        fs::write(path(root), "{ not json").expect("write garbage");
        assert!(load(root).is_empty());
    }
}
