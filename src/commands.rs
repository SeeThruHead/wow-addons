use crate::install;
use crate::manifest::{Manifest, Source};
use crate::source::{self, Release};
use crate::state::{Installed, State};
use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeSet;
use std::fs;
use std::iter;
use std::path::Path;
use ureq::Agent;

pub fn status(agent: &Agent, manifest: &Manifest, state: &State) -> Result<()> {
    let header = ["addon", "installed", "newest", "status"].map(String::from);
    let rows: Vec<[String; 4]> = iter::once(header)
        .chain(
            manifest
                .addons
                .iter()
                .map(|(name, source)| status_row(agent, manifest, state, name, source)),
        )
        .collect();
    print_table(&rows);
    let unmanaged = unmanaged_folders(manifest, state)?;
    if !unmanaged.is_empty() {
        println!("\nNot managed: {}", unmanaged.join(", "));
    }
    Ok(())
}

fn status_row(
    agent: &Agent,
    manifest: &Manifest,
    state: &State,
    name: &str,
    source: &Source,
) -> [String; 4] {
    let installed = state.addons.get(name);
    let installed_label = installed
        .map(|installed| installed.label.clone())
        .unwrap_or_else(|| "-".to_string());
    match source::latest(agent, source, &manifest.game_version) {
        Ok(release) => [
            name.to_string(),
            installed_label,
            release.label.clone(),
            verdict(installed, &release).to_string(),
        ],
        Err(error) => [
            name.to_string(),
            installed_label,
            "?".to_string(),
            format!("error: {error:#}"),
        ],
    }
}

fn verdict(installed: Option<&Installed>, release: &Release) -> &'static str {
    match installed {
        None => "not installed",
        Some(installed) if installed.version == release.version => "up to date",
        Some(_) => "update available",
    }
}

fn print_table(rows: &[[String; 4]]) {
    let widths = rows.iter().fold([0usize; 4], |widths, row| {
        [0, 1, 2, 3].map(|column| widths[column].max(row[column].chars().count()))
    });
    rows.iter().for_each(|row| {
        let line = [0, 1, 2]
            .map(|column| format!("{:width$}", row[column], width = widths[column]))
            .join("  ");
        println!("{line}  {}", row[3]);
    });
}

fn unmanaged_folders(manifest: &Manifest, state: &State) -> Result<Vec<String>> {
    let addons = manifest.addons_path();
    let owned: BTreeSet<&String> = state.owned_folders().collect();
    let entries = fs::read_dir(&addons).with_context(|| format!("listing {}", addons.display()))?;
    let unmanaged: BTreeSet<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|folder| !folder.starts_with("Blizzard_"))
        .filter(|folder| install::is_folder_name(folder))
        .filter(|folder| !owned.contains(folder))
        .collect();
    Ok(unmanaged.into_iter().collect())
}

type Progress = (State, Vec<String>);

pub fn update(agent: &Agent, manifest: &Manifest, state: State, names: &[String]) -> Result<()> {
    let selected = select(manifest, names)?;
    let (_, failures) = selected
        .into_iter()
        .fold((state, Vec::new()), |progress, (name, source)| {
            apply_update(agent, manifest, progress, name, source)
        });
    if failures.is_empty() {
        return Ok(());
    }
    failures.iter().for_each(|failure| eprintln!("{failure}"));
    bail!("{} addon(s) failed to update", failures.len())
}

fn apply_update(
    agent: &Agent,
    manifest: &Manifest,
    (state, failures): Progress,
    name: &str,
    source: &Source,
) -> Progress {
    let installed = match update_one(agent, manifest, &state, name, source) {
        Ok(Some(installed)) => installed,
        Ok(None) => return (state, failures),
        Err(error) => return (state, append(failures, format!("{error:#}"))),
    };
    let next = state.with(name, installed);
    match next.save(&manifest.state_path()) {
        Ok(()) => (next, failures),
        Err(error) => (next, append(failures, format!("{error:#}"))),
    }
}

fn append(failures: Vec<String>, failure: String) -> Vec<String> {
    failures.into_iter().chain(iter::once(failure)).collect()
}

fn select<'a>(manifest: &'a Manifest, names: &[String]) -> Result<Vec<(&'a String, &'a Source)>> {
    let unknown: Vec<&str> = names
        .iter()
        .filter(|name| !manifest.addons.contains_key(*name))
        .map(String::as_str)
        .collect();
    ensure!(unknown.is_empty(), "not in the manifest: {}", unknown.join(", "));
    Ok(manifest
        .addons
        .iter()
        .filter(|(name, _)| names.is_empty() || names.contains(name))
        .collect())
}

fn update_one(
    agent: &Agent,
    manifest: &Manifest,
    state: &State,
    name: &str,
    source: &Source,
) -> Result<Option<Installed>> {
    let release = source::latest(agent, source, &manifest.game_version)
        .with_context(|| format!("{name}: finding the newest release"))?;
    let previous = state.addons.get(name);
    if previous.is_some_and(|installed| installed.version == release.version) {
        println!("{name}: up to date ({})", release.label);
        return Ok(None);
    }
    println!("{name}: installing {}", release.label);
    let installed = install::install(agent, manifest, name, &release, previous)
        .with_context(|| format!("{name}: installing {}", release.label))?;
    println!("{name}: installed {} ({})", installed.label, installed.folders.join(", "));
    Ok(Some(installed))
}

pub fn add(
    agent: &Agent,
    manifest_path: &Path,
    manifest: Manifest,
    state: State,
    name: &str,
    source: Source,
) -> Result<()> {
    ensure!(!manifest.addons.contains_key(name), "{name} is already in the manifest");
    let manifest = manifest.with_addon(name, source);
    manifest.save(manifest_path)?;
    update(agent, &manifest, state, &[name.to_string()])
}

pub fn remove(manifest_path: &Path, manifest: Manifest, state: State, name: &str) -> Result<()> {
    ensure!(
        manifest.addons.contains_key(name) || state.addons.contains_key(name),
        "{name} is not in the manifest"
    );
    let addons = manifest.addons_path();
    state
        .addons
        .get(name)
        .map(|installed| installed.folders.as_slice())
        .unwrap_or_default()
        .iter()
        .try_for_each(|folder| install::remove_folder(&addons, folder))?;
    let state_path = manifest.state_path();
    state.without(name).save(&state_path)?;
    manifest.without_addon(name).save(manifest_path)?;
    println!("{name}: removed");
    Ok(())
}

pub fn adopt(
    manifest: &Manifest,
    state: State,
    name: &str,
    version: &str,
    folders: Vec<String>,
) -> Result<()> {
    ensure!(manifest.addons.contains_key(name), "{name} is not in the manifest; add it first");
    let addons = manifest.addons_path();
    let missing: Vec<&str> = folders
        .iter()
        .filter(|folder| !addons.join(folder).is_dir())
        .map(String::as_str)
        .collect();
    ensure!(missing.is_empty(), "not in {}: {}", addons.display(), missing.join(", "));
    let installed = Installed {
        version: version.to_string(),
        label: version.to_string(),
        folders,
    };
    state.with(name, installed).save(&manifest.state_path())?;
    println!("{name}: recorded as {version}");
    Ok(())
}
