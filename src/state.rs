use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::iter;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installed {
    pub version: String,
    pub label: String,
    pub folders: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub addons: BTreeMap<String, Installed>,
}

impl State {
    pub fn load(path: &Path) -> Result<State> {
        match fs::read_to_string(path) {
            Ok(text) => {
                serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(State::default()),
            Err(error) => Err(error).with_context(|| format!("reading {}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = serde_json::to_string_pretty(self)?;
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }

    pub fn with(self, name: &str, installed: Installed) -> State {
        let addons = self
            .addons
            .into_iter()
            .chain(iter::once((name.to_string(), installed)))
            .collect();
        State { addons }
    }

    pub fn without(self, name: &str) -> State {
        let addons = self
            .addons
            .into_iter()
            .filter(|(existing, _)| existing != name)
            .collect();
        State { addons }
    }

    pub fn owned_folders(&self) -> impl Iterator<Item = &String> {
        self.addons.values().flat_map(|installed| installed.folders.iter())
    }
}
