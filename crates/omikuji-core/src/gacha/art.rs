use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::Result;
use futures_util::{StreamExt, stream};

use super::manifest::{self, GachaManifest};
use super::module::{Target, TargetBuf};
use crate::archive_source::{download_if_changed, stored_revision};
use crate::fs_util::write_atomic;
use crate::http::{self, ResponseExt};
use crate::library::{Game, SourceKind};
use crate::media::{self, MediaSlot, MediaType, media_path, media_path_in};
use crate::settings;
use crate::store::cache;

pub const POSTER: &str = "grid";
pub const BANNER: &str = "hero";
pub const ICON: &str = "icon";
const ART_FETCHES: usize = 4;
const ART_ATTEMPTS: u32 = 3;

const KINDS: &[(&str, MediaType)] = &[
    (BANNER, MediaType::Banner),
    (POSTER, MediaType::Coverart),
    (ICON, MediaType::Icon),
];

fn asset_url(game_slug: &str, file: &str) -> String {
    settings::get()
        .assets
        .url(&format!("gacha/{game_slug}/{file}"))
        .unwrap_or_default()
}

pub fn resolve_art(manifest: &GachaManifest, kind: &str) -> String {
    asset_url(&manifest.game_slug, &format!("{kind}.png"))
}

fn edition_art(target: Target<'_>, kind: &str) -> String {
    let Target { manifest, edition } = target;
    if kind == ICON && !edition.icon.is_empty() {
        asset_url(&manifest.game_slug, &edition.icon)
    } else {
        resolve_art(manifest, kind)
    }
}

fn cached_path(manifest: &GachaManifest, kind: &str) -> PathBuf {
    cache::cache_dir("gacha").join(format!("{}_{kind}.img", manifest.game_slug))
}

pub fn cached_art(manifest: &GachaManifest, kind: &str) -> Option<String> {
    let path = cached_path(manifest, kind);
    let modified = path.metadata().ok()?.modified().ok()?;
    let version = modified.duration_since(UNIX_EPOCH).ok()?.as_millis();
    Some(format!("file://{}?{version}", path.display()))
}

pub async fn refresh_card_art(on_updated: impl Fn(&GachaManifest)) {
    stream::iter(manifest::load_all())
        .for_each_concurrent(ART_FETCHES, |manifest| {
            let on_updated = &on_updated;
            async move {
                for kind in [POSTER, BANNER] {
                    match http::with_retries(ART_ATTEMPTS, |_| refresh_art(&manifest, kind)).await {
                        Ok(true) => on_updated(&manifest),
                        Ok(false) => {}
                        Err(e) => tracing::warn!("{} {kind}: {e:#}", manifest.game_slug),
                    }
                }
            }
        })
        .await;
}

async fn refresh_art(manifest: &GachaManifest, kind: &str) -> Result<bool> {
    refresh_file(&resolve_art(manifest, kind), &cached_path(manifest, kind)).await
}

pub async fn refresh_library_icons(games: &[Game], on_updated: impl Fn(&str)) {
    stream::iter(games.iter().filter(|game| has_default_icon(game)))
        .for_each_concurrent(ART_FETCHES, |game| {
            let on_updated = &on_updated;
            async move {
                let id = &game.metadata.id;
                match http::with_retries(ART_ATTEMPTS, |_| refresh_library_icon(game)).await {
                    Ok(true) => on_updated(id),
                    Ok(false) => {}
                    Err(e) => tracing::warn!("{id} icon: {e:#}"),
                }
            }
        })
        .await;
}

fn has_default_icon(game: &Game) -> bool {
    let id = &game.metadata.id;
    game.source.kind == SourceKind::Gacha
        && game.metadata.icon.is_empty()
        && media_path(id, &MediaType::Icon).is_file()
        && !media::has_picked_icon(id)
}

async fn refresh_library_icon(game: &Game) -> Result<bool> {
    let owned = TargetBuf::for_game(game)?;
    let url = edition_art(owned.target(), ICON);
    refresh_file(&url, &media_path(&game.metadata.id, &MediaType::Icon)).await
}

async fn refresh_file(url: &str, path: &Path) -> Result<bool> {
    let revision_file = path.with_extension("etag");
    let stored = stored_revision(path, &revision_file);
    let Some(revision) = download_if_changed(url, path, stored.as_deref()).await? else {
        return Ok(false);
    };
    write_atomic(&revision_file, revision)?;
    Ok(true)
}

pub fn fetch_into_library_cache(
    slot: MediaSlot,
    target: Target<'_>,
    game_id: &str,
    mut on_asset: impl FnMut(&MediaType),
) {
    for (kind, lib_type) in KINDS {
        let url = edition_art(target, kind);
        if url.is_empty() {
            tracing::error!("assets.fetch_url is empty");
            return;
        }
        match download_to(&url, &media_path_in(slot, game_id, lib_type)) {
            Ok(()) => {
                if let MediaType::Icon = lib_type {
                    media::forget_picked_icon(slot, game_id);
                }
                on_asset(lib_type);
            }
            Err(e) => tracing::error!("{} fetch failed: {}", kind, e),
        }
    }
}

fn download_to(url: &str, dest: &Path) -> Result<()> {
    let resp = http::blocking_client().get(url).send()?.check()?;
    write_atomic(dest, &resp.bytes()?)?;
    Ok(())
}
