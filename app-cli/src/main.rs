// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, bail};
use app_core::index::Index;
use app_core::vault::Vault;
use app_runtime::AppPaths;
use app_sync::SecretKind;
use app_sync::secrets;
use clap::{Parser, Subcommand};
use serde_json::json;

// shortcut: fixed result cap, add a `--limit` flag when callers need paging.
const SEARCH_LIMIT: usize = 20;

/// ksic — local-first developer workspace.
#[derive(Parser)]
#[command(name = "ksic", version, about, disable_help_subcommand = true)]
struct Cli {
    /// Vault folder; defaults to the vault in settings.json, else the current directory.
    #[arg(long, global = true, value_name = "DIR")]
    vault: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Vault location, note count and index state.
    Vault {
        #[command(subcommand)]
        command: VaultCommand,
    },
    /// List and show notes as stored on disk.
    Note {
        #[command(subcommand)]
        command: NoteCommand,
    },
    /// Full-text search over note titles and bodies.
    Search {
        /// Words to match; every word must appear in the note.
        query: String,
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Build or update the derived index.
    Index {
        #[command(subcommand)]
        command: IndexCommand,
    },
    /// Store, delete or inspect OS keyring secrets.
    // Hidden while remote sync is dormant (D-0034); the commands still work.
    #[command(hide = true)]
    Secret {
        #[command(subcommand)]
        command: SecretCommand,
    },
}

#[derive(Subcommand)]
enum VaultCommand {
    /// Print the vault root, note count and index location.
    Info {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum NoteCommand {
    /// List note paths relative to the vault.
    Ls {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Print one note's exact bytes.
    Show {
        /// Note path relative to the vault.
        path: String,
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum IndexCommand {
    /// Rebuild the index from scratch and report the note count.
    Rebuild,
    /// Update the index by comparing it with the vault.
    Rescan,
}

#[derive(Subcommand)]
enum SecretCommand {
    /// Store one secret read from one line of stdin.
    Set {
        #[arg(value_parser = parse_secret_kind)]
        kind: SecretKind,
    },
    /// Delete a stored secret.
    Delete {
        #[arg(value_parser = parse_secret_kind)]
        kind: SecretKind,
    },
    /// Show whether each secret is present in the OS keyring.
    Status,
}

fn parse_secret_kind(value: &str) -> Result<SecretKind, String> {
    value
        .parse()
        .map_err(|error: app_sync::SecretError| error.to_string())
}

fn main() -> ExitCode {
    // Parse first: `--help`, `--version` and usage errors exit before the runtime
    // creates directories or log files.
    let cli = Cli::parse();
    let runtime = match app_runtime::init() {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("ksic: {err}");
            return ExitCode::FAILURE;
        }
    };

    match run(&runtime.paths, &cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ksic: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Write one line; a closed pipe (`| head`) is a normal end of output, not a panic.
fn print_line(text: impl std::fmt::Display) -> anyhow::Result<()> {
    match writeln!(io::stdout().lock(), "{text}") {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn run(paths: &AppPaths, cli: &Cli) -> anyhow::Result<()> {
    if let Command::Secret { command } = &cli.command {
        return run_secret(command);
    }
    let vault = Vault::open(vault_dir(paths, cli)?)?;
    let index_path = paths.index_path(vault.root());

    match &cli.command {
        // Secret commands return before this point; they need no vault.
        Command::Secret { .. } => Ok(()),
        Command::Vault { command } => match command {
            VaultCommand::Info { json } => vault_info(&vault, &index_path, *json),
        },
        Command::Note { command } => match command {
            NoteCommand::Ls { json } => note_ls(&vault, *json),
            NoteCommand::Show { path, json } => note_show(&vault, path, *json),
        },
        Command::Search { query, json } => search(&vault, &index_path, query, *json),
        Command::Index { command } => match command {
            IndexCommand::Rebuild => rebuild(&vault, &index_path),
            IndexCommand::Rescan => rescan(&vault, &index_path),
        },
    }
}

/// `--vault`, else the vault in settings.json, else the current directory.
fn vault_dir(paths: &AppPaths, cli: &Cli) -> anyhow::Result<PathBuf> {
    match cli
        .vault
        .clone()
        .or_else(|| app_runtime::Config::load(paths).settings.vault)
    {
        Some(path) => Ok(path),
        None => std::env::current_dir().context("could not read the current directory"),
    }
}

fn run_secret(command: &SecretCommand) -> anyhow::Result<()> {
    match command {
        SecretCommand::Set { kind } => secret_set(*kind, &mut io::stdin().lock()),
        SecretCommand::Delete { kind } => secret_delete(*kind),
        SecretCommand::Status => secret_status(),
    }
}

fn secret_set(kind: SecretKind, input: &mut dyn BufRead) -> anyhow::Result<()> {
    let mut line = String::new();
    input
        .read_line(&mut line)
        .context("could not read the secret from stdin")?;
    let value = line.trim_end_matches(['\r', '\n']);
    if value.is_empty() {
        bail!("no secret given on stdin; nothing stored");
    }
    secrets::set(kind, value)?;
    print_line(format!("stored {} secret", kind.as_str()))?;
    Ok(())
}

fn secret_delete(kind: SecretKind) -> anyhow::Result<()> {
    if secrets::delete(kind)? {
        print_line(format!("deleted {} secret", kind.as_str()))?;
    } else {
        print_line(format!("no {} secret stored", kind.as_str()))?;
    }
    Ok(())
}

fn secret_status() -> anyhow::Result<()> {
    for kind in SecretKind::ALL {
        let state = if secrets::status(kind)? {
            "present"
        } else {
            "absent"
        };
        print_line(format!("{}: {state}", kind.as_str()))?;
    }
    Ok(())
}

fn vault_info(vault: &Vault, index_path: &Path, json: bool) -> anyhow::Result<()> {
    let note_count = vault.list_notes()?.len();
    let indexed = if index_path.is_file() {
        Some(open_index(index_path, vault)?.note_paths()?.len())
    } else {
        None
    };

    if json {
        print_line(serde_json::to_string(&json!({
            "root": vault.root().to_string_lossy(),
            "notes": note_count,
            "index": index_path.to_string_lossy(),
            "indexed": indexed,
        }))?)?;
    } else {
        print_line(format!("root: {}", vault.root().display()))?;
        print_line(format!("notes: {note_count}"))?;
        match indexed {
            Some(indexed) => {
                print_line(format!("index: {} ({indexed} notes)", index_path.display()))?
            }
            None => print_line(format!(
                "index: {} (not built; run `ksic index rebuild`)",
                index_path.display()
            ))?,
        }
    }
    Ok(())
}

fn note_ls(vault: &Vault, json: bool) -> anyhow::Result<()> {
    let notes = vault.list_notes()?;
    if json {
        print_line(serde_json::to_string(&notes)?)?;
    } else {
        for note in notes {
            print_line(note)?;
        }
    }
    Ok(())
}

fn note_show(vault: &Vault, path: &str, json: bool) -> anyhow::Result<()> {
    let content = vault.read_note(path)?;
    if json {
        print_line(serde_json::to_string(
            &json!({ "path": path, "text": content.text }),
        )?)?;
    } else {
        let mut stdout = io::stdout().lock();
        match stdout.write_all(content.text.as_bytes()) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
            Err(error) => return Err(error.into()),
        }
        if let Err(error) = stdout.flush()
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }
    }
    Ok(())
}

fn search(vault: &Vault, index_path: &Path, query: &str, json: bool) -> anyhow::Result<()> {
    let hits = open_index(index_path, vault)?.search(query, SEARCH_LIMIT)?;
    if json {
        let hits: Vec<_> = hits
            .iter()
            .map(|hit| {
                json!({
                    "path": hit.path,
                    "title": hit.title,
                    "snippet": hit.snippet,
                })
            })
            .collect();
        print_line(serde_json::to_string(&hits)?)?;
    } else {
        for hit in hits {
            print_line(format!("{}: {}", hit.path, one_line(&hit.snippet)))?;
        }
    }
    Ok(())
}

fn rebuild(vault: &Vault, index_path: &Path) -> anyhow::Result<()> {
    let mut index = open_index_for_write(index_path)?;
    let indexed = index.rebuild(vault)?;
    print_line(format!("indexed {indexed} notes"))?;
    Ok(())
}

fn rescan(vault: &Vault, index_path: &Path) -> anyhow::Result<()> {
    let stats = app_runtime::rescan(vault, index_path)?;
    print_line(format!(
        "indexed {}, unchanged {}, removed {}",
        stats.indexed, stats.unchanged, stats.removed
    ))?;
    Ok(())
}

fn open_index(index_path: &Path, vault: &Vault) -> anyhow::Result<Index> {
    if !index_path.is_file() {
        bail!(
            "no index for {}; run `ksic --vault {} index rebuild`",
            vault.root().display(),
            vault.root().display()
        );
    }
    open_index_for_write(index_path)
}

fn open_index_for_write(index_path: &Path) -> anyhow::Result<Index> {
    Index::open(index_path).with_context(|| {
        format!(
            "could not open index {}; run `ksic index rebuild`",
            index_path.display()
        )
    })
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_hides_the_dormant_secret_commands() {
        use clap::CommandFactory;
        let help = Cli::command().render_long_help().to_string();
        assert!(help.contains("search"), "{help}");
        assert!(!help.contains("secret"), "{help}");
        // Hidden, not removed.
        assert!(Cli::try_parse_from(["ksic", "secret", "status"]).is_ok());
    }

    #[test]
    fn the_configured_vault_is_the_default() {
        let config = tempfile::tempdir().expect("config");
        let vault = tempfile::tempdir().expect("vault");
        std::fs::write(
            config.path().join("settings.json"),
            format!(r#"{{"vault":{:?}}}"#, vault.path().to_str().expect("utf-8")),
        )
        .expect("settings");
        let paths = AppPaths::from_dirs(
            config.path().to_path_buf(),
            config.path().join("data"),
            config.path().join("state"),
        );
        let cli = Cli::try_parse_from(["ksic", "note", "ls"]).expect("parse");
        assert_eq!(vault_dir(&paths, &cli).expect("vault"), vault.path());
        run(&paths, &cli).expect("lists the configured vault");
        let cli =
            Cli::try_parse_from(["ksic", "--vault", "/elsewhere", "note", "ls"]).expect("parse");
        assert_eq!(
            vault_dir(&paths, &cli).expect("vault"),
            PathBuf::from("/elsewhere")
        );
    }

    #[test]
    fn secret_commands_round_trip_against_the_mock_store() {
        keyring_core::set_default_store(
            keyring_core::mock::Store::new().expect("mock keyring store"),
        );

        let mut input: &[u8] = b"test-secret\n";
        secret_set(SecretKind::CalDav, &mut input).expect("set");
        assert!(secrets::status(SecretKind::CalDav).expect("status"));

        secret_delete(SecretKind::CalDav).expect("delete");
        assert!(!secrets::status(SecretKind::CalDav).expect("status"));

        let mut empty: &[u8] = b"\n";
        assert!(secret_set(SecretKind::WebDav, &mut empty).is_err());
        assert!("bad-name".parse::<SecretKind>().is_err());
    }
}
