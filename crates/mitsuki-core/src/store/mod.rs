pub mod cache;
pub mod cloud_saves;
pub mod dlc;
pub mod epic;
pub mod game;
pub mod gog;
pub mod nile;
pub mod playtime;
pub mod registry;
mod setup_marker;
pub mod size_text;
pub mod steam;

use crate::desktop;
use crate::downloads;
use crate::library::{Game, SourceKind};
use anyhow::Result;

pub use dlc::Dlc;
pub use game::{CardState, StoreGame};

pub struct UpdateInfo {
    pub from_version: String,
    pub to_version: String,
}

pub fn full_banner(source: &str, app_id: &str) -> Option<String> {
    match source {
        "epic" => epic::full_banner(app_id),
        "gog" => cached_banner(gog::load_cached_library(), app_id),
        "nile" => cached_banner(nile::load_cached_library(), app_id),
        _ => None,
    }
}

fn cached_banner(games: Vec<StoreGame>, app_id: &str) -> Option<String> {
    games
        .into_iter()
        .find(|g| g.app_name == app_id)
        .and_then(|g| g.banner)
}

pub fn uninstall(game: &Game) -> Result<()> {
    let app_id = &game.source.app_id;
    if app_id.is_empty() {
        anyhow::bail!("'{}' has no store app id", game.metadata.name);
    }
    downloads::manager().cancel_app(app_id);
    match game.source.kind {
        SourceKind::Epic => epic::uninstall(app_id)?,
        SourceKind::Gog => gog::uninstall(app_id, &game.metadata.name)?,
        SourceKind::Nile => nile::uninstall(app_id)?,
        kind => anyhow::bail!("{} games have no store uninstall", kind.as_str()),
    }
    if let Err(e) = desktop::delete_game(game) {
        tracing::error!("failed to remove game file: {}", e);
    }
    Ok(())
}
