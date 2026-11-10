mod commands;
mod http;
mod install;
mod manifest;
mod paths;
mod source;
mod state;

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use manifest::{Manifest, Source};
use state::State;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "wow-addons",
    version,
    about = "Install and update WoW addons from CurseForge and GitHub releases"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Show each addon's installed and newest version (the default)")]
    Status,
    #[command(about = "Install missing addons and update outdated ones (all, or the named ones)")]
    Update { names: Vec<String> },
    #[command(about = "Add an addon to the manifest and install it")]
    Add {
        name: String,
        #[arg(long, help = "CurseForge project ID")]
        curseforge: Option<u64>,
        #[arg(long, help = "GitHub owner/repo whose releases hold the zip")]
        github: Option<String>,
        #[arg(long, help = "Release tag prefix, such as spoken/v")]
        tag_prefix: Option<String>,
    },
    #[command(about = "Delete an addon's folders and drop it from the manifest")]
    Remove { name: String },
    #[command(about = "Record an addon that is already installed, without downloading it")]
    Adopt {
        name: String,
        #[arg(help = "CurseForge file ID or GitHub tag that is installed")]
        version: String,
        #[arg(required = true, help = "The addon's folders in AddOns")]
        folders: Vec<String>,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("wow-addons: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    let manifest_path = paths::manifest();
    let manifest = Manifest::load(&manifest_path)?;
    let state = State::load(&manifest.state_path())?;
    let agent = http::agent();
    match cli.command.unwrap_or(Command::Status) {
        Command::Status => commands::status(&agent, &manifest, &state),
        Command::Update { names } => commands::update(&agent, &manifest, state, &names),
        Command::Add {
            name,
            curseforge,
            github,
            tag_prefix,
        } => {
            let source = source_from(curseforge, github, tag_prefix)?;
            commands::add(&agent, &manifest_path, manifest, state, &name, source)
        }
        Command::Remove { name } => commands::remove(&manifest_path, manifest, state, &name),
        Command::Adopt {
            name,
            version,
            folders,
        } => commands::adopt(&manifest, state, &name, &version, folders),
    }
}

fn source_from(
    curseforge: Option<u64>,
    github: Option<String>,
    tag_prefix: Option<String>,
) -> Result<Source> {
    match (curseforge, github, tag_prefix) {
        (Some(curseforge), None, None) => Ok(Source::CurseForge { curseforge }),
        (None, Some(github), Some(tag_prefix)) => Ok(Source::GitHub { github, tag_prefix }),
        _ => bail!("give --curseforge <project id>, or --github <owner/repo> with --tag-prefix <prefix>"),
    }
}
