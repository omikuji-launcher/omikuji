use anyhow::Result;
use discord_rich_presence::{
    DiscordIpc, DiscordIpcClient,
    activity::{Activity, ActivityType, Assets, StatusDisplayType, Timestamps},
};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::app_settings::AppSettings;
use crate::library::Game;
use crate::media;

const APP_ID: &str = "1503896994018623709";
const LAUNCHER_LOGO: &str = "https://raw.githubusercontent.com/omikuji-launcher/omikuji/master/crates/omikuji/qml/icons/app.png";

fn client_cell() -> &'static Mutex<Option<DiscordIpcClient>> {
    static CELL: OnceLock<Mutex<Option<DiscordIpcClient>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(None))
}

fn url_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static CELL: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    CELL.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn set_playing(game: &Game) {
    if !game.system.discord_rpc {
        return;
    }

    let game = game.clone();
    std::thread::spawn(move || {
        let image = image_url_for(&game).unwrap_or_else(|| LAUNCHER_LOGO.to_string());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let mut activity = Activity::new()
            .name(&game.metadata.name)
            .activity_type(ActivityType::Playing)
            .status_display_type(StatusDisplayType::Name)
            .timestamps(Timestamps::new().start(now))
            .assets(
                Assets::new()
                    .large_image(&image)
                    .large_text(&game.metadata.name),
            );

        if AppSettings::load().behavior.discord_show_launcher {
            activity = activity.state("Playing on Omikuji");
        }

        if let Err(e) = send_activity(activity) {
            tracing::error!("set_playing failed: {}", e);
        }
    });
}

pub fn clear() {
    std::thread::spawn(|| {
        if let Err(e) = clear_activity_inner() {
            tracing::error!("clear failed: {}", e);
        }
    });
}

fn send_activity(activity: Activity) -> Result<()> {
    let mut guard = client_cell().lock().unwrap();
    if let Some(c) = guard.as_mut()
        && c.set_activity(activity.clone()).is_ok()
    {
        return Ok(());
    }
    *guard = None;
    let mut c = DiscordIpcClient::new(APP_ID);
    c.connect()?;
    c.set_activity(activity)?;
    *guard = Some(c);
    Ok(())
}

fn clear_activity_inner() -> Result<()> {
    let mut guard = client_cell().lock().unwrap();
    if let Some(c) = guard.as_mut()
        && let Err(e) = c.clear_activity()
    {
        *guard = None;
        return Err(e.into());
    }
    Ok(())
}

fn image_url_for(game: &Game) -> Option<String> {
    let manual = game.metadata.icon.trim();
    if manual.starts_with("https://") || manual.starts_with("http://") {
        return Some(manual.to_string());
    }
    media::icon_source(&game.metadata.id).or_else(|| searched_icon_url(game))
}

fn searched_icon_url(game: &Game) -> Option<String> {
    let key = game.slug();

    {
        let cache = url_cache().lock().unwrap();
        if let Some(cached) = cache.get(&key) {
            return cached.clone();
        }
    }

    let result = media::sgdb_icon_url(&game.metadata.name).ok().flatten();
    url_cache().lock().unwrap().insert(key, result.clone());
    result
}
