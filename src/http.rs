use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;
use ureq::Agent;

const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) wow-addons/0.1";

pub fn agent() -> Agent {
    Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_recv_body(Some(Duration::from_secs(3600)))
        .build()
        .into()
}

pub fn get_json<T: DeserializeOwned>(agent: &Agent, url: &str) -> Result<T> {
    let request = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/json");
    let request = match github_token(url) {
        Some(token) => request.header("Authorization", format!("Bearer {token}")),
        None => request,
    };
    let mut response = request.call().with_context(|| format!("GET {url}"))?;
    response
        .body_mut()
        .read_json()
        .with_context(|| format!("reading the JSON from {url}"))
}

pub fn download(agent: &Agent, url: &str, dest: &Path) -> Result<()> {
    let partial = dest.with_extension("part");
    let response = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .call()
        .with_context(|| format!("GET {url}"))?;
    let mut reader = response.into_body().into_reader();
    let mut file = fs::File::create(&partial)
        .with_context(|| format!("creating {}", partial.display()))?;
    io::copy(&mut reader, &mut file).with_context(|| format!("downloading {url}"))?;
    fs::rename(&partial, dest).with_context(|| format!("moving the download to {}", dest.display()))
}

fn github_token(url: &str) -> Option<String> {
    if !url.starts_with("https://api.github.com/") {
        return None;
    }
    env::var("GITHUB_TOKEN")
        .or_else(|_| env::var("GH_TOKEN"))
        .ok()
        .filter(|token| !token.is_empty())
}
