use crate::paths;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Source {
    CurseForge { curseforge: u64 },
    GitHub { github: String, tag_prefix: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub addons_dir: String,
    pub game_version: String,
    #[serde(default)]
    pub addons: BTreeMap<String, Source>,
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Manifest> {
        let text = fs::read_to_string(path).with_context(|| {
            format!(
                "reading {} (it lists addons_dir, game_version and [addons])",
                path.display()
            )
        })?;
        toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = toml::to_string_pretty(self)?;
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }

    pub fn addons_path(&self) -> PathBuf {
        paths::expand_home(&self.addons_dir)
    }

    pub fn work_dir(&self) -> PathBuf {
        self.interface_dir().join(".wow-addons")
    }

    pub fn state_path(&self) -> PathBuf {
        self.interface_dir().join("wow-addons-state.json")
    }

    fn interface_dir(&self) -> PathBuf {
        let addons = self.addons_path();
        addons.parent().map(Path::to_path_buf).unwrap_or(addons)
    }

    pub fn with_addon(self, name: &str, source: Source) -> Manifest {
        let addons = self
            .addons
            .into_iter()
            .chain(iter::once((name.to_string(), source)))
            .collect();
        Manifest { addons, ..self }
    }

    pub fn without_addon(self, name: &str) -> Manifest {
        let addons = self
            .addons
            .into_iter()
            .filter(|(existing, _)| existing != name)
            .collect();
        Manifest { addons, ..self }
    }
}
