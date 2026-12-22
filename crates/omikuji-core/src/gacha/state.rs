use std::path::PathBuf;

use crate::gachas_dir;

pub fn version_file(game_slug: &str, edition_id: &str) -> PathBuf {
    gachas_dir()
        .join(game_slug)
        .join(format!("{}.version", edition_id))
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
