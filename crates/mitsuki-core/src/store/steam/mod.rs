pub mod api;
mod art;
pub mod local;
pub mod shortcuts;

use anyhow::Result;

use crate::library::Game;
use crate::store::StoreGame;

pub use api::{SteamApi, SteamGame};
pub use art::StoreArt;
pub use local::{
    AppManifest, SteamUser, find_steam_dir, get_active_steamid64, get_installed_games,
    get_steam_users,
};

pub fn is_steam_installed() -> bool {
    find_steam_dir().is_some()
}

pub fn store_games() -> Vec<StoreGame> {
    let installed = get_installed_games();
    let appids: Vec<&str> = installed.iter().map(|g| g.appid.as_str()).collect();
    let art = StoreArt::of_all(&appids);
    let mut games: Vec<StoreGame> = installed
        .into_iter()
        .zip(art)
        .map(|(g, art)| StoreGame {
            banner: Some(art.header),
            coverart: Some(art.cover),
            icon: None,
            is_installed: g.is_installed(),
            install_path: None,
            title: g.name,
            app_name: g.appid,
        })
        .collect();
    games.sort_by_cached_key(|g| g.title.to_lowercase());
    games
}

pub type SteamPlaytimeMap = std::collections::HashMap<String, (f64, u64)>;

// empty api_key means no remote sync, local process-tracking still populates playtime
// blocking http; call from std::thread::spawn, panics inside tokio runtime
pub fn fetch_playtime_data(api_key: &str) -> Result<SteamPlaytimeMap> {
    if api_key.is_empty() {
        return Ok(SteamPlaytimeMap::default());
    }

    let steamid = get_active_steamid64().ok_or_else(|| anyhow::anyhow!("no steam user found"))?;

    let api = SteamApi::with_key(api_key.to_string());
    let steam_games = api.get_owned_games(&steamid)?;

    Ok(steam_games
        .into_iter()
        .filter_map(|g| {
            let appid = g.appid.to_string();
            let playtime = g.playtime_forever.map(|m| m as f64 / 60.0);
            let last_played = g.rtime_last_played.unwrap_or(0);
            playtime.map(|p| (appid, (p, last_played)))
        })
        .collect())
}

pub fn apply_playtime(game: &mut Game, (playtime_hours, last_played_ts): (f64, u64)) {
    game.metadata.playtime = playtime_hours;

    if last_played_ts > 0 {
        game.metadata.last_played = chrono::DateTime::from_timestamp(last_played_ts as i64, 0)
            .map(|dt| dt.format("%b %d, %Y").to_string())
            .unwrap_or_default();
    }
}
