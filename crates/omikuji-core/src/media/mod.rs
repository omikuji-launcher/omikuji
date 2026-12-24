use crate::background;
use crate::fs_util::write_atomic;
use crate::http::{self, ResponseExt};
use crate::settings;
use crate::store::steam::StoreArt;
use crate::template_vars::TemplateVars;
use anyhow::{Context, Result};
use fs_err as fs;
use reqwest::blocking;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

mod sources;

pub use sources::{
    forget as forget_picked_icon, has_live as has_picked_icon, web_safe as icon_source,
};

#[derive(Debug, Clone)]
pub enum MediaType {
    Banner,
    Coverart,
    Icon,
    ShowcaseBackground,
}

impl MediaType {
    pub fn suffix(&self) -> &str {
        match self {
            MediaType::Banner => "banner",
            MediaType::Coverart => "coverart",
            MediaType::Icon => "icon",
            MediaType::ShowcaseBackground => "showcase_background",
        }
    }

    pub fn extension(&self) -> &str {
        match self {
            MediaType::Icon => "png",
            MediaType::ShowcaseBackground => "webp",
            _ => "jpg",
        }
    }

    pub fn from_suffix(suffix: &str) -> Option<Self> {
        ALL_TYPES.into_iter().find(|t| t.suffix() == suffix)
    }

    fn sgdb_endpoint(&self) -> &'static str {
        match self {
            MediaType::Banner | MediaType::ShowcaseBackground => HERO_ENDPOINT,
            MediaType::Coverart => GRID_ENDPOINT,
            MediaType::Icon => ICON_ENDPOINT,
        }
    }

    fn sgdb_query(&self) -> &'static [(&'static str, &'static str)] {
        match self {
            MediaType::Coverart => &GRID_QUERY,
            MediaType::Banner | MediaType::ShowcaseBackground => &[],
            MediaType::Icon => &ICON_QUERY,
        }
    }
}

pub const ALL_TYPES: [MediaType; 4] = [
    MediaType::Banner,
    MediaType::Coverart,
    MediaType::Icon,
    MediaType::ShowcaseBackground,
];

#[derive(Debug, Clone, Copy)]
pub enum MediaSlot {
    Live,
    Pending,
}

impl MediaSlot {
    fn infix(&self) -> &str {
        match self {
            MediaSlot::Live => "",
            MediaSlot::Pending => ".pending",
        }
    }
}

const SGDB_BASE: &str = "https://www.steamgriddb.com/api/v2";
const ICON_ENDPOINT: &str = "icons";
const GRID_ENDPOINT: &str = "grids";
const HERO_ENDPOINT: &str = "heroes";
const ICON_DIMENSION: &str = "512";
const ICON_QUERY: [(&str, &str); 1] = [("dimensions", ICON_DIMENSION)];
const GRID_QUERY: [(&str, &str); 1] = [("dimensions", "600x900")];
const ANIMATED_HERO_QUERY: [(&str, &str); 2] = [("types", "animated"), ("mimes", "image/webp")];
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const ICO_MIME: &str = "image/vnd.microsoft.icon";
const BUILTIN_SGDB_API_KEY: &str = "b0e57477a2e9665d6e1789d72cf0f334";

fn sgdb_api_key() -> String {
    let custom = settings::get().media.sgdb_api_key.trim().to_string();
    if custom.is_empty() {
        BUILTIN_SGDB_API_KEY.into()
    } else {
        custom
    }
}

#[derive(Debug, Deserialize)]
struct SgdbResponse<T> {
    success: bool,
    data: Option<T>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SgdbGame {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SgdbAsset {
    pub url: String,
    #[serde(default)]
    pub thumb: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
}

impl SgdbAsset {
    fn is_ico(&self) -> bool {
        self.mime == ICO_MIME
    }

    fn rank(&self) -> (bool, u64) {
        (!self.is_ico(), self.width as u64 * self.height as u64)
    }
}

fn best_icon(assets: impl IntoIterator<Item = SgdbAsset>) -> Option<String> {
    assets
        .into_iter()
        .reduce(|best, a| if a.rank() > best.rank() { a } else { best })
        .map(|a| a.url)
}

pub fn slugify(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;

    let nfd: String = name.nfd().collect();
    let ascii: String = nfd.chars().filter(|c| c.is_ascii()).collect();
    let lower = ascii.to_lowercase();

    let cleaned: String = lower
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-')
        .collect();

    // collapse whitespace/dashes into single dashes
    let mut slug = String::new();
    let mut prev_dash = true;
    for c in cleaned.chars() {
        if c == ' ' || c == '-' {
            if !prev_dash {
                slug.push('-');
                prev_dash = true;
            }
        } else {
            slug.push(c);
            prev_dash = false;
        }
    }

    if slug.ends_with('-') {
        slug.pop();
    }

    slug
}

fn cache_dir() -> PathBuf {
    crate::cache_dir().join("images")
}

pub fn media_path_in(slot: MediaSlot, game_id: &str, media_type: &MediaType) -> PathBuf {
    cache_dir().join(format!(
        "{}_{}{}.{}",
        game_id,
        media_type.suffix(),
        slot.infix(),
        media_type.extension()
    ))
}

pub fn media_path(game_id: &str, media_type: &MediaType) -> PathBuf {
    media_path_in(MediaSlot::Live, game_id, media_type)
}

pub fn commit_pending(game_id: &str) {
    for media_type in ALL_TYPES {
        let pending = media_path_in(MediaSlot::Pending, game_id, &media_type);
        if marks_removal(&pending) {
            remove_media(game_id, &media_type);
        } else if pending.is_file() {
            let live = media_path_in(MediaSlot::Live, game_id, &media_type);
            if let Err(e) = fs::rename(&pending, &live) {
                tracing::error!("committing pending art: {e}");
            } else if let MediaType::Icon = media_type {
                sources::commit(game_id);
            }
        }
    }
}

fn marks_removal(pending: &Path) -> bool {
    pending.metadata().is_ok_and(|meta| meta.len() == 0)
}

pub fn queue_removal(game_id: &str, media_type: &MediaType) -> Result<()> {
    let pending = media_path_in(MediaSlot::Pending, game_id, media_type);
    if media_path(game_id, media_type).is_file() {
        fs::write(pending, [])?;
    } else if pending.is_file() {
        fs::remove_file(pending)?;
    }
    Ok(())
}

pub fn has_pending(game_id: &str) -> bool {
    ALL_TYPES
        .iter()
        .any(|media_type| media_path_in(MediaSlot::Pending, game_id, media_type).is_file())
}

pub fn discard_pending(game_id: &str) {
    for media_type in ALL_TYPES {
        let _ = fs::remove_file(media_path_in(MediaSlot::Pending, game_id, &media_type));
    }
    sources::forget(MediaSlot::Pending, game_id);
}

pub fn resolve_image(game_id: &str, manual_override: &str, media_type: &MediaType) -> String {
    if !manual_override.is_empty() {
        return resolve_override(manual_override);
    }

    for slot in [MediaSlot::Pending, MediaSlot::Live] {
        let path = media_path_in(slot, game_id, media_type);
        if marks_removal(&path) {
            return String::new();
        }
        if path.exists() {
            return format!("file://{}", path.to_string_lossy());
        }
    }

    String::new()
}

fn resolve_override(manual_override: &str) -> String {
    to_qml_url(&TemplateVars::global().expand(manual_override))
}

fn to_qml_url(s: &str) -> String {
    if s.starts_with("file://") || s.starts_with("http://") || s.starts_with("https://") {
        s.to_string()
    } else if s.starts_with('/') {
        format!("file://{}", s)
    } else {
        s.to_string()
    }
}
pub fn fetch_media_blocking_with<F>(
    slot: MediaSlot,
    game_id: &str,
    game_name: &str,
    mut on_asset: F,
) -> FetchResult
where
    F: FnMut(&MediaType),
{
    let mut result = FetchResult::default();

    let sgdb_id = match sgdb_search(game_name) {
        Ok(Some(id)) => id,
        Ok(None) => {
            tracing::warn!("sgdb: no match for '{}'", game_name);
            return result;
        }
        Err(e) => {
            tracing::error!("sgdb search failed for '{}': {}", game_name, e);
            return result;
        }
    };

    let dir = cache_dir();
    if let Err(e) = fs::create_dir_all(&dir) {
        tracing::error!("failed to create cache dir: {}", e);
        return result;
    }

    // coverart first, card binds to this and it's ~5x smaller than hero
    for media_type in [MediaType::Coverart, MediaType::Banner, MediaType::Icon] {
        let endpoint = media_type.sgdb_endpoint();
        let url = match sgdb_best_asset(&media_type, sgdb_id) {
            Ok(Some(u)) => u,
            Ok(None) => {
                tracing::debug!("sgdb {} no data for game {}", endpoint, sgdb_id);
                continue;
            }
            Err(e) => {
                tracing::error!("sgdb {} lookup failed: {}", endpoint, e);
                continue;
            }
        };
        tracing::debug!("sgdb {} -> {}", endpoint, url);
        let dest = media_path_in(slot, game_id, &media_type);
        match download_into(slot, game_id, &media_type, &url) {
            Ok(n) => {
                tracing::debug!("sgdb {} wrote {} bytes -> {}", endpoint, n, dest.display());
                result.record(&media_type, dest);
                on_asset(&media_type);
            }
            Err(e) => tracing::error!("sgdb {} download failed: {}", endpoint, e),
        }
    }

    result
}

fn sgdb_get<T: DeserializeOwned>(url: reqwest::Url) -> Result<T> {
    let client = blocking::Client::builder()
        .user_agent("omikuji")
        .build()
        .context("building sgdb client")?;

    let resp = client
        .get(url.clone())
        .bearer_auth(sgdb_api_key())
        .send()
        .with_context(|| format!("requesting {}", url))?;

    let resp = resp.check()?;

    resp.json::<T>()
        .with_context(|| format!("parsing sgdb response from {}", url))
}

pub fn sgdb_icon_url(name: &str) -> Result<Option<String>> {
    let Some(id) = sgdb_search(name)? else {
        return Ok(None);
    };
    let web_safe = sgdb_icon_assets(id)?.into_iter().filter(|a| !a.is_ico());
    Ok(best_icon(web_safe))
}

pub fn sgdb_search_games(name: &str) -> Result<Vec<SgdbGame>> {
    let mut url = reqwest::Url::parse(SGDB_BASE).unwrap();
    url.path_segments_mut()
        .unwrap()
        .extend(["search", "autocomplete", name]);
    let resp: SgdbResponse<Vec<SgdbGame>> = sgdb_get(url)?;
    if !resp.success {
        anyhow::bail!("sgdb search api reported failure for '{}'", name);
    }

    let needle = name.to_lowercase();
    let mut games = resp.data.unwrap_or_default();
    games.sort_by_key(|g| std::cmp::Reverse((g.name.to_lowercase() == needle, g.verified)));
    Ok(games)
}

fn sgdb_search(name: &str) -> Result<Option<u64>> {
    let games = sgdb_search_games(name)?;
    let Some(pick) = games.first() else {
        return Ok(None);
    };

    tracing::debug!(
        "sgdb match for '{}' -> '{}' (id {}, verified {})",
        name,
        pick.name,
        pick.id,
        pick.verified
    );
    Ok(Some(pick.id))
}

fn sgdb_assets(endpoint: &str, game_id: u64, query: &[(&str, &str)]) -> Result<Vec<SgdbAsset>> {
    let mut url = reqwest::Url::parse(SGDB_BASE).unwrap();
    url.path_segments_mut()
        .unwrap()
        .extend([endpoint, "game", &game_id.to_string()]);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query.iter().copied());
    }
    let resp: SgdbResponse<Vec<SgdbAsset>> = sgdb_get(url)?;
    if !resp.success {
        anyhow::bail!(
            "sgdb {} api reported failure for game {}",
            endpoint,
            game_id
        );
    }
    Ok(resp.data.unwrap_or_default())
}

pub fn sgdb_assets_for(media_type: &MediaType, game_id: u64) -> Result<Vec<SgdbAsset>> {
    match media_type {
        MediaType::Icon => sgdb_icon_assets(game_id),
        MediaType::ShowcaseBackground => {
            let mut assets = sgdb_assets(HERO_ENDPOINT, game_id, &ANIMATED_HERO_QUERY)?;
            assets.extend(sgdb_assets(HERO_ENDPOINT, game_id, &[])?);
            Ok(assets)
        }
        _ => sgdb_assets(media_type.sgdb_endpoint(), game_id, media_type.sgdb_query()),
    }
}

fn sgdb_best_asset(media_type: &MediaType, game_id: u64) -> Result<Option<String>> {
    let assets = sgdb_assets_for(media_type, game_id)?;
    Ok(match media_type {
        MediaType::Icon => best_icon(assets),
        _ => assets.into_iter().next().map(|a| a.url),
    })
}

fn sgdb_icon_assets(game_id: u64) -> Result<Vec<SgdbAsset>> {
    let preferred = sgdb_assets(ICON_ENDPOINT, game_id, &ICON_QUERY)?;
    if !preferred.is_empty() {
        return Ok(preferred);
    }
    tracing::debug!(
        "sgdb icons: no {}px asset for game {}, retrying unfiltered",
        ICON_DIMENSION,
        game_id
    );
    sgdb_assets(ICON_ENDPOINT, game_id, &[])
}

fn download_blocking(url: &str, dest: &Path) -> Result<usize> {
    let resp = http::blocking_client()
        .get(url)
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .with_context(|| format!("downloading {}", url))?;

    let resp = resp.check()?;

    let bytes = resp.bytes()?;
    if bytes.is_empty() {
        anyhow::bail!("empty response from {}", url);
    }

    write_atomic(dest, &bytes)?;
    Ok(bytes.len())
}

pub fn download_into(
    slot: MediaSlot,
    game_id: &str,
    media_type: &MediaType,
    url: &str,
) -> Result<usize> {
    fs::create_dir_all(cache_dir()).context("creating media cache dir")?;
    let written = download_blocking(url, &media_path_in(slot, game_id, media_type))?;
    if let MediaType::Icon = media_type {
        sources::set(slot, game_id, url);
    }
    Ok(written)
}

#[derive(Debug, Default)]
pub struct FetchResult {
    pub banner: Option<PathBuf>,
    pub coverart: Option<PathBuf>,
    pub icon: Option<PathBuf>,
}

impl FetchResult {
    fn record(&mut self, media_type: &MediaType, path: PathBuf) {
        match media_type {
            MediaType::Banner => self.banner = Some(path),
            MediaType::Coverart => self.coverart = Some(path),
            MediaType::Icon => self.icon = Some(path),
            MediaType::ShowcaseBackground => {}
        }
    }
}

pub fn fetch_steam_media_blocking_with<F>(
    slot: MediaSlot,
    appid: &str,
    mut on_asset: F,
) -> FetchResult
where
    F: FnMut(&MediaType),
{
    let mut result = FetchResult::default();

    let dir = cache_dir();
    if let Err(e) = fs::create_dir_all(&dir) {
        tracing::error!("failed to create cache dir: {}", e);
        return result;
    }

    let mut fetch_first = |media_type: MediaType, urls: &[String]| {
        let fetched = urls.iter().any(|url| {
            download_into(slot, appid, &media_type, url)
                .inspect_err(|e| {
                    tracing::warn!("steam {} download failed: {}", media_type.suffix(), e)
                })
                .is_ok()
        });
        if fetched {
            result.record(&media_type, media_path_in(slot, appid, &media_type));
            on_asset(&media_type);
        }
    };

    let art = StoreArt::of(appid);
    fetch_first(MediaType::Coverart, &[art.cover]);
    fetch_first(MediaType::Banner, &[art.hero, art.header]);
    match sgdb_steam_icon(appid) {
        Ok(Some(url)) => fetch_first(MediaType::Icon, &[url]),
        Ok(None) => tracing::debug!("sgdb has no icon for steam app {}", appid),
        Err(e) => tracing::warn!("sgdb icon lookup failed for steam app {}: {}", appid, e),
    }

    result
}

fn sgdb_steam_icon(appid: &str) -> Result<Option<String>> {
    let mut url = reqwest::Url::parse(SGDB_BASE).unwrap();
    url.path_segments_mut()
        .unwrap()
        .extend(["games", "steam", appid]);
    let resp: SgdbResponse<SgdbGame> = sgdb_get(url)?;
    match resp.data {
        Some(game) => sgdb_best_asset(&MediaType::Icon, game.id),
        None => Ok(None),
    }
}

fn remove_media(game_id: &str, media_type: &MediaType) {
    for slot in [MediaSlot::Pending, MediaSlot::Live] {
        let path = media_path_in(slot, game_id, media_type);
        if path.exists()
            && let Err(e) = fs::remove_file(&path)
        {
            tracing::warn!("failed to remove {}: {e}", media_type.suffix());
        }
    }
    if let MediaType::Icon = media_type {
        for slot in [MediaSlot::Live, MediaSlot::Pending] {
            sources::forget(slot, game_id);
        }
        let _ = fs::remove_file(media_path(game_id, media_type).with_extension("etag"));
    }
}

pub fn remove_cached_media(game_id: &str) {
    for media_type in ALL_TYPES {
        remove_media(game_id, &media_type);
    }
}

pub fn copy_cached_media(from_id: &str, to_id: &str) {
    for media_type in ALL_TYPES {
        let src = media_path(from_id, &media_type);
        if src.exists()
            && let Err(e) = fs::copy(&src, media_path(to_id, &media_type))
        {
            tracing::warn!("failed to copy cached {}: {e}", media_type.suffix());
        }
    }
    sources::copy(from_id, to_id);
}

pub fn fetch_cached_image(cache_path: &Path, url: &str, key: String) -> Option<String> {
    static INFLIGHT: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    if cache_path.exists() {
        return Some(format!("file://{}", cache_path.display()));
    }
    {
        let mut guard = INFLIGHT.lock().unwrap();
        if guard.iter().any(|k| k == &key) {
            return Some(url.to_string());
        }
        guard.push(key.clone());
    }

    let path = cache_path.to_path_buf();
    let fetch_url = url.to_string();
    background::detach(async move {
        match http::client().get(&fetch_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(bytes) = resp.bytes().await
                    && let Err(e) = write_atomic(&path, &bytes)
                {
                    tracing::error!("image cache write failed {}: {}", path.display(), e);
                }
            }
            Ok(resp) => tracing::warn!("image fetch {} returned {}", fetch_url, resp.status()),
            Err(e) => tracing::error!("image fetch failed {}: {}", fetch_url, e),
        }
        let mut guard = INFLIGHT.lock().unwrap();
        guard.retain(|k| k != &key);
    });

    Some(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify() {
        assert_eq!(slugify("Honkai: Star Rail"), "honkai-star-rail");
        assert_eq!(
            slugify("The Witcher 3: Wild Hunt"),
            "the-witcher-3-wild-hunt"
        );
        assert_eq!(slugify("DOOM"), "doom");
        assert_eq!(slugify("Half-Life 2"), "half-life-2");
        assert_eq!(slugify("  spaces  everywhere  "), "spaces-everywhere");
        assert_eq!(slugify("Nier: Automata™"), "nier-automata");
    }

    #[test]
    fn test_media_path() {
        let path = media_path("abc123", &MediaType::Coverart);
        assert!(path.to_string_lossy().contains("abc123_coverart.jpg"));

        let path = media_path("abc123", &MediaType::Icon);
        assert!(path.to_string_lossy().contains("abc123_icon.png"));
    }

    #[test]
    fn test_resolve_image_manual_override() {
        let result = resolve_image("abc123", "/custom/path.jpg", &MediaType::Coverart);
        assert_eq!(result, "file:///custom/path.jpg");

        let result = resolve_image("abc123", "file:///already/url.jpg", &MediaType::Coverart);
        assert_eq!(result, "file:///already/url.jpg");

        let result = resolve_image("abc123", "https://cdn.example/x.jpg", &MediaType::Coverart);
        assert_eq!(result, "https://cdn.example/x.jpg");
    }

    #[test]
    fn test_resolve_image_empty() {
        let result = resolve_image("nonexistent_id", "", &MediaType::Coverart);
        assert_eq!(result, "");
    }
}
