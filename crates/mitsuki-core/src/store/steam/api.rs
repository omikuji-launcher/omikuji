use crate::http::ResponseExt;
use anyhow::{Context, Result};
use reqwest::blocking;
use serde::Deserialize;

pub(super) const API_BASE: &str = "https://api.steampowered.com";

pub struct SteamApi {
    api_key: String,
}

impl SteamApi {
    pub fn with_key(api_key: String) -> Self {
        Self { api_key }
    }

    pub fn get_owned_games(&self, steamid: &str) -> Result<Vec<SteamGame>> {
        let url = format!(
            "{}/IPlayerService/GetOwnedGames/v0001/?key={}&steamid={}&format=json&include_appinfo=1&include_played_free_games=1",
            API_BASE, self.api_key, steamid
        );

        let resp = blocking::get(&url)
            .with_context(|| "requesting steam api".to_string())?
            .check()?;

        let data: ApiResponse = resp.json().with_context(|| "parsing steam api response")?;

        Ok(data.response.games.unwrap_or_default())
    }
}

#[derive(Debug, Deserialize)]
struct ApiResponse {
    response: ResponseData,
}

#[derive(Debug, Deserialize)]
struct ResponseData {
    games: Option<Vec<SteamGame>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SteamGame {
    pub appid: u64,
    pub name: Option<String>,
    pub playtime_forever: Option<u32>,
    pub playtime_windows_forever: Option<u32>,
    pub playtime_mac_forever: Option<u32>,
    pub playtime_linux_forever: Option<u32>,
    pub rtime_last_played: Option<u64>,
    pub img_icon_url: Option<String>,
    pub img_logo_url: Option<String>,
    pub has_community_visible_stats: Option<bool>,
    pub content_descriptorids: Option<Vec<u32>>,
    pub has_leaderboards: Option<bool>,
}
