use crate::http;
use crate::manifest::Manifest;
use crate::source::Release;
use crate::state::Installed;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use ureq::Agent;
use zip::ZipArchive;

pub fn install(
    agent: &Agent,
    manifest: &Manifest,
    name: &str,
    release: &Release,
    previous: Option<&Installed>,
) -> Result<Installed> {
    let addons = manifest.addons_path();
    let work = manifest.work_dir();
    let archive = work.join(format!("{name}.zip"));
    let staging = work.join("staging").join(name);
    fs::create_dir_all(&work).with_context(|| format!("creating {}", work.display()))?;
    http::download(agent, &release.url, &archive)?;
    remove_path(&staging)?;
    let folders = extract(&archive, &staging)?;
    ensure!(!folders.is_empty(), "the archive has no addon folders");
    previous
        .map(|installed| installed.folders.as_slice())
        .unwrap_or_default()
        .iter()
        .chain(folders.iter())
        .try_for_each(|folder| remove_folder(&addons, folder))?;
    folders.iter().try_for_each(|folder| {
        fs::rename(staging.join(folder), addons.join(folder))
            .with_context(|| format!("moving {folder} into {}", addons.display()))
    })?;
    remove_path(&staging)?;
    remove_path(&archive)?;
    Ok(Installed {
        version: release.version.clone(),
        label: release.label.clone(),
        folders,
    })
}

fn extract(archive: &Path, dest: &Path) -> Result<Vec<String>> {
    let file = fs::File::open(archive).with_context(|| format!("opening {}", archive.display()))?;
    let mut zip = ZipArchive::new(file).with_context(|| format!("reading {}", archive.display()))?;
    let entries: Vec<String> = zip
        .file_names()
        .map(|entry| entry.map(|name| name.into_owned()))
        .collect::<Result<_, _>>()
        .with_context(|| format!("listing {}", archive.display()))?;
    let folders: BTreeSet<String> = entries
        .iter()
        .filter_map(|entry| entry.split_once('/').map(|(top, _)| top.to_string()))
        .filter(|top| is_folder_name(top))
        .collect();
    zip.extract(dest).with_context(|| format!("unpacking {}", archive.display()))?;
    Ok(folders.into_iter().collect())
}

pub fn remove_folder(addons: &Path, folder: &str) -> Result<()> {
    ensure!(is_folder_name(folder), "refusing to remove {folder:?}: not an addon folder name");
    remove_path(&addons.join(folder))
}

pub fn is_folder_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    if name.starts_with('.') {
        return false;
    }
    if name.starts_with("__MACOSX") {
        return false;
    }
    !name.contains(['/', '\\'])
}

fn remove_path(path: &Path) -> Result<()> {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    let removed = if metadata.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    removed.with_context(|| format!("removing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::is_folder_name;

    #[test]
    fn addon_folders_are_accepted() {
        assert!(is_folder_name("BlizzMove"));
        assert!(is_folder_name("Spoken_Quests"));
    }

    #[test]
    fn names_that_could_escape_or_hide_are_refused() {
        ["", ".", "..", ".hidden", "a/b", "a\\b", "__MACOSX"]
            .iter()
            .for_each(|name| assert!(!is_folder_name(name), "{name:?} was accepted"));
    }
}
