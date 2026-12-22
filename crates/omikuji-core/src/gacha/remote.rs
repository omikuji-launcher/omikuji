use std::collections::HashSet;

use anyhow::{Context, Result, anyhow, bail};
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::Mutex;
use tokio::task;

use super::manifest::{GachaManifest, LEGACY_MANIFEST_FILE, MANIFEST_FILE};
use super::wasm;
use crate::fs_util::write_atomic;
use crate::gachas_dir;
use crate::http::{self, ResponseExt};
use crate::settings;

#[derive(Debug, Deserialize)]
struct IndexFile {
    schema_version: u32,
    gachas: Vec<String>,
}

const INDEX_SCHEMA_VERSION: u32 = 3;

static LAST_FETCHED: Mutex<u32> = Mutex::const_new(0);

pub async fn ensure_all_fetched() -> Result<u32> {
    let mut fetched = match LAST_FETCHED.try_lock() {
        Ok(fetched) => fetched,
        Err(_) => {
            let fetched = LAST_FETCHED.lock().await;
            if *fetched > 0 {
                return Ok(*fetched);
            }
            fetched
        }
    };
    *fetched = 0;
    *fetched = fetch_all().await?;
    Ok(*fetched)
}

async fn fetch_all() -> Result<u32> {
    let base = settings::get()
        .assets
        .base()
        .ok_or_else(|| anyhow!("assets.fetch_url in settings.toml is empty"))?
        .to_string();
    let root = http::join_url(&base, "gacha");

    super::state::flatten_publisher_dirs_once();
    let client = http::client();
    let index = fetch_index(client, &root).await?;

    let mut written: u32 = 0;
    let mut modules = HashSet::new();
    for game in &index.gachas {
        match fetch_one(client, &base, game, &mut modules).await {
            Ok(()) => written += 1,
            Err(e) => tracing::error!("{}: {:#}", game, e),
        }
    }
    Ok(written)
}

async fn get_text(client: &Client, url: &str) -> Result<String> {
    Ok(client.get(url).send().await?.check()?.text().await?)
}

async fn fetch_index(client: &Client, root: &str) -> Result<IndexFile> {
    let url = format!("{root}/index.toml");
    let parsed: IndexFile = toml::from_str(&get_text(client, &url).await?)
        .with_context(|| format!("invalid gacha index from {url}"))?;
    if parsed.schema_version != INDEX_SCHEMA_VERSION {
        bail!(
            "gacha index schema_version {} not supported (expected {})",
            parsed.schema_version,
            INDEX_SCHEMA_VERSION
        );
    }
    Ok(parsed)
}

async fn fetch_one(
    client: &Client,
    base: &str,
    game: &str,
    modules: &mut HashSet<String>,
) -> Result<()> {
    let url = http::join_url(base, &format!("gacha/{game}/{MANIFEST_FILE}"));
    let body = get_text(client, &url).await?;

    // validate before writing; dont drop broken manifests next to good ones pleaseee
    let manifest =
        GachaManifest::parse(&body).with_context(|| format!("invalid manifest from {url}"))?;
    let module = manifest.module;
    if !module.is_empty() && !modules.contains(&module) {
        fetch_module(client, base, &module)
            .await
            .with_context(|| format!("module {module}"))?;
        modules.insert(module);
    }

    let dir = gachas_dir().join(game);
    write_atomic(&dir.join(MANIFEST_FILE), &body)?;
    let _ = fs_err::remove_file(dir.join(LEGACY_MANIFEST_FILE));
    Ok(())
}

async fn fetch_module(client: &Client, base: &str, name: &str) -> Result<()> {
    let url = http::join_url(base, &format!("modules/{name}.wasm"));
    let body = client.get(&url).send().await?.check()?.bytes().await?;
    let name = name.to_string();
    task::spawn_blocking(move || wasm::store(&name, &body)).await?
}
