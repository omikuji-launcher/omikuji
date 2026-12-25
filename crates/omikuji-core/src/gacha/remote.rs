use std::collections::HashSet;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use futures_util::{FutureExt, StreamExt, future, stream};
use reqwest::Client;
use tokio::sync::Mutex;
use tokio::task;
use tokio::time::timeout;

use super::index::{self, GachaIndex};
use super::manifest::{self, GachaManifest, MANIFEST_FILE};
use super::wasm;
use crate::background;
use crate::fs_util::write_atomic;
use crate::gachas_dir;
use crate::http::{self, ResponseExt};
use crate::settings;

const REFRESH_WAIT: Duration = Duration::from_secs(20);
const PARALLEL_FETCHES: usize = 8;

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

pub fn wait_for_refresh() {
    let waited = background::block_on(|| async {
        timeout(REFRESH_WAIT, LAST_FETCHED.lock()).await.map(drop)
    });
    match waited {
        Ok(Ok(())) => {}
        Ok(Err(_)) => tracing::warn!("gacha refresh took too long to wait for"),
        Err(e) => tracing::warn!("couldn't wait for the gacha refresh: {e}"),
    }
}

async fn fetch_all() -> Result<u32> {
    let base = settings::get()
        .assets
        .base()
        .ok_or_else(|| anyhow!("assets.fetch_url in settings.toml is empty"))?
        .to_string();
    let root = http::join_url(&base, "gacha");

    let client = http::client();
    let index = fetch_index(client, &root).await?;

    let manifests: Vec<FetchedManifest> = stream::iter(&index.gachas)
        .map(|game| fetch_manifest(client, &base, game).map(move |fetched| logged(game, fetched)))
        .buffer_unordered(PARALLEL_FETCHES)
        .filter_map(future::ready)
        .collect()
        .await;

    let wanted: HashSet<&String> = manifests.iter().flat_map(|m| &m.modules).collect();
    let stored: HashSet<&String> = stream::iter(wanted)
        .map(|module| {
            fetch_module(client, &base, module)
                .map(move |fetched| logged(module, fetched).map(|()| module))
        })
        .buffer_unordered(PARALLEL_FETCHES)
        .filter_map(future::ready)
        .collect()
        .await;

    let written = manifests
        .iter()
        .filter_map(|manifest| logged(&manifest.game, manifest.save(&stored)))
        .count();
    Ok(written as u32)
}

fn logged<T>(name: &str, result: Result<T>) -> Option<T> {
    result
        .inspect_err(|e| tracing::error!("{name}: {e:#}"))
        .ok()
}

struct FetchedManifest {
    game: String,
    body: String,
    modules: HashSet<String>,
}

impl FetchedManifest {
    fn save(&self, stored: &HashSet<&String>) -> Result<()> {
        if let Some(missing) = self.modules.iter().find(|module| !stored.contains(module)) {
            bail!("module {missing} is missing");
        }
        let path = gachas_dir().join(&self.game).join(MANIFEST_FILE);
        write_atomic(&path, &self.body)?;
        Ok(())
    }
}

async fn get_text(client: &Client, url: &str) -> Result<String> {
    Ok(client.get(url).send().await?.check()?.text().await?)
}

async fn fetch_index(client: &Client, root: &str) -> Result<GachaIndex> {
    let url = http::join_url(root, index::FILE);
    let body = get_text(client, &url).await?;
    let index =
        GachaIndex::parse(&body).with_context(|| format!("invalid gacha index from {url}"))?;
    if let Err(e) = index::save(&body) {
        tracing::warn!("couldn't save the gacha index: {e:#}");
    }
    Ok(index)
}

async fn fetch_manifest(client: &Client, base: &str, game: &str) -> Result<FetchedManifest> {
    let url = http::join_url(base, &format!("gacha/{game}/{MANIFEST_FILE}"));
    let body = get_text(client, &url).await?;

    // validate before writing; dont drop broken manifests next to good ones pleaseee
    let manifest =
        GachaManifest::parse(&body).with_context(|| format!("invalid manifest from {url}"))?;
    for (field, editions) in manifest::unknown_fields(&body)? {
        tracing::warn!("{game}: unknown field `{field}` in {}", editions.join(", "));
    }
    Ok(FetchedManifest {
        game: game.to_string(),
        body,
        modules: manifest.editions.into_iter().map(|e| e.module).collect(),
    })
}

async fn fetch_module(client: &Client, base: &str, name: &str) -> Result<()> {
    let url = http::join_url(base, &format!("modules/{name}.wasm"));
    let body = client.get(&url).send().await?.check()?.bytes().await?;
    let name = name.to_string();
    task::spawn_blocking(move || wasm::store(&name, &body)).await?
}
