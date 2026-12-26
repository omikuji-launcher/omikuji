use cxx_qt_lib::QString;
use mitsuki_core::template_vars::TemplateVars;
use std::path::Path;

pub fn expand_path(path: &QString) -> String {
    TemplateVars::global().expand(&path.to_string())
}

pub fn path_qstring(path: &Path) -> QString {
    QString::from(&*path.to_string_lossy())
}

pub fn csv_ids(csv: &QString) -> Vec<String> {
    csv.to_string()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub mod app_settings;
pub mod archive_manager;
pub mod components;
pub mod defaults;
pub mod download_model;
pub mod epic_model;
pub mod gacha_model;
pub mod game_model;
pub mod gamepad;
pub mod gog_model;
pub mod input_mode;
pub mod library_watcher;
pub mod log_highlighter;
pub mod nile_model;
pub mod ofuda;
pub mod paths;
pub mod rename_migration;
pub mod saves;
pub mod scripts;
pub mod steam_model;
pub mod store_model;
#[allow(clippy::absolute_paths)]
pub mod text_edits;
pub mod tray;
