use std::path::PathBuf;

use crate::gachas_dir;

pub fn version_file(manifest_id: &str, edition_id: &str) -> PathBuf {
    gachas_dir()
        .join(manifest_id)
        .join(format!("{}.version", edition_id))
}

pub fn read_installed_version(manifest_id: &str, edition_id: &str) -> Option<String> {
    let path = version_file(manifest_id, edition_id);
    fs_err::read_to_string(&path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn write_installed_version(manifest_id: &str, edition_id: &str, version: &str) {
    let path = version_file(manifest_id, edition_id);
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
