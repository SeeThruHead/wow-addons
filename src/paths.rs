use std::env;
use std::path::PathBuf;

fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

pub fn manifest() -> PathBuf {
    env::var_os("WOW_ADDONS_CONFIG")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| config_dir().join("wow-addons").join("addons.toml"))
}

fn config_dir() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
}

pub fn expand_home(path: &str) -> PathBuf {
    path.strip_prefix("~/")
        .map(|rest| home().join(rest))
        .unwrap_or_else(|| PathBuf::from(path))
}
