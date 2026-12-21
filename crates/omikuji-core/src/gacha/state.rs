use std::path::PathBuf;

use super::manifest::{LEGACY_MANIFEST_FILE, MANIFEST_FILE};
use crate::fs_util::move_dir_all;
use crate::gachas_dir;

pub fn game_state_dir(game_slug: &str) -> PathBuf {
    flatten_publisher_dirs_once();
    gachas_dir().join(game_slug)
}

pub fn version_file(game_slug: &str, edition_id: &str) -> PathBuf {
    game_state_dir(game_slug).join(format!("{}.version", edition_id))
}

pub fn read_installed_version(game_slug: &str, edition_id: &str) -> Option<String> {
    let path = version_file(game_slug, edition_id);
    fs_err::read_to_string(&path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn write_installed_version(game_slug: &str, edition_id: &str, version: &str) {
    let path = version_file(game_slug, edition_id);
    if let Some(parent) = path.parent()
        && let Err(e) = fs_err::create_dir_all(parent)
    {
        tracing::error!("{e}");
        return;
    }
    if let Err(e) = fs_err::write(&path, version) {
        tracing::error!("{e}");
    }
}

// TODO: cleanup in 1/2 releases
pub fn flatten_publisher_dirs_once() {
    static FLATTENED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    FLATTENED.get_or_init(|| {
        let root = gachas_dir();
        let Ok(entries) = fs_err::read_dir(&root) else {
            return;
        };
        for publisher in entries.flatten().map(|e| e.path()) {
            let is_game = [MANIFEST_FILE, LEGACY_MANIFEST_FILE]
                .iter()
                .any(|file| publisher.join(file).exists());
            if !publisher.is_dir() || is_game {
                continue;
            }
            let Ok(games) = fs_err::read_dir(&publisher) else {
                continue;
            };
            for game in games.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                let Some(name) = game.file_name() else {
                    continue;
                };
                let dest = root.join(name);
                match move_dir_all(&game, &dest) {
                    Ok(()) => {
                        let _ = fs_err::remove_dir(&game);
                        tracing::info!("moved {} to {}", game.display(), dest.display());
                    }
                    Err(e) => tracing::warn!("couldn't move {}: {}", game.display(), e),
                }
            }
            let _ = fs_err::remove_dir(&publisher);
        }
    });
}
