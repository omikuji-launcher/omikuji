use std::collections::HashMap;

use anyhow::Result;
use reqwest::Url;
use serde::Deserialize;
use serde_json::json;

use super::api::API_BASE;
use crate::http::{self, ResponseExt};

const LISTED: &str = "https://shared.akamai.steamstatic.com/store_item_assets";
const UNLISTED: &str = "https://cdn.akamai.steamstatic.com/steam/apps";
const BATCH: usize = 50;

pub struct StoreArt {
    pub cover: String,
    pub hero: String,
    pub header: String,
}

impl StoreArt {
    pub fn of(appid: &str) -> Self {
        let assets = lookup(&[appid]).remove(appid).unwrap_or_default();
        Self::new(appid, &assets)
    }

    pub fn of_all(appids: &[&str]) -> Vec<Self> {
        let assets: HashMap<String, Assets> = appids.chunks(BATCH).flat_map(lookup).collect();
        let unlisted = Assets::default();
        appids
            .iter()
            .map(|appid| Self::new(appid, assets.get(*appid).unwrap_or(&unlisted)))
            .collect()
    }

    fn new(appid: &str, assets: &Assets) -> Self {
        let url = |listed: &Option<String>, usual: &str| match listed {
            Some(file) => {
                let path = assets.asset_url_format.replace("${FILENAME}", file);
                format!("{LISTED}/{path}")
            }
            None => format!("{UNLISTED}/{appid}/{usual}"),
        };
        Self {
            cover: url(&assets.library_capsule, "library_600x900.jpg"),
            hero: url(&assets.library_hero, "library_hero.jpg"),
            header: url(&assets.header, "header.jpg"),
        }
    }
}

#[derive(Deserialize)]
struct Answer {
    response: Items,
}

#[derive(Deserialize)]
struct Items {
    #[serde(default)]
    store_items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    appid: u64,
    #[serde(default)]
    assets: Assets,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Assets {
    asset_url_format: String,
    library_capsule: Option<String>,
    library_hero: Option<String>,
    header: Option<String>,
}

fn lookup(appids: &[&str]) -> HashMap<String, Assets> {
    fetch(appids)
        .inspect_err(|e| tracing::warn!("steam art lookup failed: {e:#}"))
        .unwrap_or_default()
}

fn fetch(appids: &[&str]) -> Result<HashMap<String, Assets>> {
    let ids: Vec<_> = appids
        .iter()
        .filter_map(|appid| appid.parse::<u64>().ok())
        .map(|appid| json!({ "appid": appid }))
        .collect();
    let query = json!({
        "ids": ids,
        "context": { "country_code": "US" },
        "data_request": { "include_assets": true },
    });
    let url = Url::parse_with_params(
        &format!("{API_BASE}/IStoreBrowseService/GetItems/v1/"),
        [("input_json", query.to_string())],
    )?;
    let answer: Answer = http::blocking_client().get(url).send()?.check()?.json()?;
    Ok(answer
        .response
        .store_items
        .into_iter()
        .map(|item| (item.appid.to_string(), item.assets))
        .collect())
}
