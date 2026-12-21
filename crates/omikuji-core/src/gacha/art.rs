use std::path::Path;

use super::manifest::GachaManifest;
use crate::fs_util::write_atomic;
use crate::http::{self, ResponseExt};
use crate::media::{MediaSlot, MediaType, media_path_in};
use crate::settings;

const KINDS: &[(&str, MediaType)] = &[
    ("hero", MediaType::Banner),
    ("grid", MediaType::Coverart),
    ("icon", MediaType::Icon),
];

fn asset_url(game_slug: &str, kind: &str) -> String {
    let base = settings::get().assets.fetch_url.trim().to_string();
    if base.is_empty() {
        return String::new();
    }
    format!(
        "{}/gacha/{}/{}.png",
        base.trim_end_matches('/'),
        game_slug,
        kind
    )
}

pub fn resolve_art(manifest: &GachaManifest, kind: &str) -> String {
    asset_url(&manifest.game_slug, kind)
}

pub fn fetch_into_library_cache(
    slot: MediaSlot,
    manifest: &GachaManifest,
    game_id: &str,
    mut on_asset: impl FnMut(&MediaType),
) {
    for (kind, lib_type) in KINDS {
        let url = resolve_art(manifest, kind);
        if url.is_empty() {
            tracing::error!("assets.fetch_url is empty");
            return;
        }
        match download_to(&url, &media_path_in(slot, game_id, lib_type)) {
            Ok(()) => on_asset(lib_type),
            Err(e) => tracing::error!("{} fetch failed: {}", kind, e),
        }
    }
}

fn download_to(url: &str, dest: &Path) -> anyhow::Result<()> {
    let resp = http::blocking_client().get(url).send()?.check()?;
    write_atomic(dest, &resp.bytes()?)?;
    Ok(())
}
