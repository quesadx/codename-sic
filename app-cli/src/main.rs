use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, bail};
use app_core::index::Index;
use app_core::vault::Vault;
use app_runtime::AppPaths;
use clap::{Parser, Subcommand};
use serde_json::json;

// shortcut: fixed result cap, add a `--limit` flag when callers need paging.
const SEARCH_LIMIT: usize = 20;

/// sic — local-first developer workspace.
#[derive(Parser)]
#[command(name = "sic", version, about, disable_help_subcommand = true)]
struct Cli {
    /// Vault folder; defaults to the current directory.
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

fn main() -> ExitCode {
    let runtime = match app_runtime::init() {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("sic: {err}");
            return ExitCode::FAILURE;
        }
    };
    let cli = Cli::parse();

    match run(&runtime.paths, &cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("sic: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(paths: &AppPaths, cli: &Cli) -> anyhow::Result<()> {
    let vault = match &cli.vault {
        Some(path) => Vault::open(path)?,
        None => {
            Vault::open(std::env::current_dir().context("could not read the current directory")?)?
        }
    };
    let index_path = paths.index_path(vault.root());

    match &cli.command {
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

fn vault_info(vault: &Vault, index_path: &Path, json: bool) -> anyhow::Result<()> {
    let note_count = vault.list_notes()?.len();
    let indexed = if index_path.is_file() {
        Some(open_index(index_path, vault)?.note_paths()?.len())
    } else {
        None
    };

    if json {
        println!(
            "{}",
            serde_json::to_string(&json!({
                "root": vault.root().to_string_lossy(),
                "notes": note_count,
                "index": index_path.to_string_lossy(),
                "indexed": indexed,
            }))?
        );
    } else {
        println!("root: {}", vault.root().display());
        println!("notes: {note_count}");
        match indexed {
            Some(indexed) => println!("index: {} ({indexed} notes)", index_path.display()),
            None => println!(
                "index: {} (not built; run `sic index rebuild`)",
                index_path.display()
            ),
        }
    }
    Ok(())
}

fn note_ls(vault: &Vault, json: bool) -> anyhow::Result<()> {
    let notes = vault.list_notes()?;
    if json {
        println!("{}", serde_json::to_string(&notes)?);
    } else {
        for note in notes {
            println!("{note}");
        }
    }
    Ok(())
}

fn note_show(vault: &Vault, path: &str, json: bool) -> anyhow::Result<()> {
    let content = vault.read_note(path)?;
    if json {
        println!(
            "{}",
            serde_json::to_string(&json!({ "path": path, "text": content.text }))?
        );
    } else {
        let mut stdout = io::stdout().lock();
        stdout.write_all(content.text.as_bytes())?;
        stdout.flush()?;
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
        println!("{}", serde_json::to_string(&hits)?);
    } else {
        for hit in hits {
            println!("{}: {}", hit.path, one_line(&hit.snippet));
        }
    }
    Ok(())
}

fn rebuild(vault: &Vault, index_path: &Path) -> anyhow::Result<()> {
    let mut index = open_index_for_write(index_path)?;
    let indexed = index.rebuild(vault)?;
    println!("indexed {indexed} notes");
    Ok(())
}

fn rescan(vault: &Vault, index_path: &Path) -> anyhow::Result<()> {
    let stats = app_runtime::rescan(vault, index_path)?;
    println!(
        "indexed {}, unchanged {}, removed {}",
        stats.indexed, stats.unchanged, stats.removed
    );
    Ok(())
}

fn open_index(index_path: &Path, vault: &Vault) -> anyhow::Result<Index> {
    if !index_path.is_file() {
        bail!(
            "no index for {}; run `sic --vault {} index rebuild`",
            vault.root().display(),
            vault.root().display()
        );
    }
    open_index_for_write(index_path)
}

fn open_index_for_write(index_path: &Path) -> anyhow::Result<Index> {
    Index::open(index_path).with_context(|| {
        format!(
            "could not open index {}; run `sic index rebuild`",
            index_path.display()
        )
    })
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
