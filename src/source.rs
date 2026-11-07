use crate::http;
use crate::manifest::Source;
use anyhow::{Context, Result};
use serde::Deserialize;
use ureq::Agent;

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub label: String,
    pub url: String,
}

pub fn latest(agent: &Agent, source: &Source, game_version: &str) -> Result<Release> {
    match source {
        Source::CurseForge { curseforge } => curseforge_latest(agent, *curseforge, game_version),
        Source::GitHub { github, tag_prefix } => github_latest(agent, github, tag_prefix),
    }
}

#[derive(Deserialize)]
struct CurseForgeFiles {
    data: Vec<CurseForgeFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CurseForgeFile {
    id: u64,
    file_name: String,
    game_versions: Vec<String>,
}

const CURSEFORGE_PAGE_SIZE: u32 = 50;

fn curseforge_latest(agent: &Agent, project: u64, game_version: &str) -> Result<Release> {
    let url = format!(
        "https://www.curseforge.com/api/v1/mods/{project}/files?pageIndex=0&pageSize={CURSEFORGE_PAGE_SIZE}&sort=dateCreated&sortDescending=true&removeAlphas=true"
    );
    let files: CurseForgeFiles = http::get_json(agent, &url)?;
    let file = files
        .data
        .into_iter()
        .find(|file| supports(file, game_version))
        .with_context(|| {
            format!("CurseForge project {project} has no file for game version {game_version} among its newest {CURSEFORGE_PAGE_SIZE}")
        })?;
    Ok(Release {
        version: file.id.to_string(),
        label: file.file_name.trim_end_matches(".zip").to_string(),
        url: format!("https://www.curseforge.com/api/v1/mods/{project}/files/{}/download", file.id),
    })
}

fn supports(file: &CurseForgeFile, game_version: &str) -> bool {
    let minor_prefix = format!("{game_version}.");
    file.game_versions
        .iter()
        .any(|version| version == game_version || version.starts_with(&minor_prefix))
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

fn github_latest(agent: &Agent, repo: &str, tag_prefix: &str) -> Result<Release> {
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=100");
    let releases: Vec<GitHubRelease> = http::get_json(agent, &url)?;
    let (tag, url) = releases
        .into_iter()
        .filter(|release| is_stable_match(release, tag_prefix))
        .find_map(|release| {
            let asset = release.assets.iter().find(|asset| asset.name.ends_with(".zip"))?;
            let url = asset.browser_download_url.clone();
            Some((release.tag_name, url))
        })
        .with_context(|| format!("{repo} has no stable release tagged {tag_prefix}* with a .zip asset"))?;
    Ok(Release {
        version: tag.clone(),
        label: tag,
        url,
    })
}

fn is_stable_match(release: &GitHubRelease, tag_prefix: &str) -> bool {
    if release.prerelease {
        return false;
    }
    if release.draft {
        return false;
    }
    release.tag_name.starts_with(tag_prefix)
}

#[cfg(test)]
mod tests {
    use super::{CurseForgeFile, supports};

    fn file_for(versions: &[&str]) -> CurseForgeFile {
        CurseForgeFile {
            id: 1,
            file_name: "Addon-1.zip".to_string(),
            game_versions: versions.iter().map(|version| version.to_string()).collect(),
        }
    }

    #[test]
    fn a_patch_of_the_game_version_matches() {
        assert!(supports(&file_for(&["2.5.6", "1.60.1"]), "1.60"));
    }

    #[test]
    fn other_game_versions_do_not_match() {
        assert!(!supports(&file_for(&["1.15.9", "12.1.5"]), "1.60"));
    }

    #[test]
    fn a_shorter_version_is_not_a_prefix_match() {
        assert!(!supports(&file_for(&["1.60.1"]), "1.6"));
    }
}
