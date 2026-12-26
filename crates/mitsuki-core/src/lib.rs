pub use anyhow;

pub mod app_settings;
pub mod archive;
pub mod archive_source;
pub mod background;
pub mod changelog;
pub mod components;
pub mod components_config;
pub mod config_root;
pub mod defaults;
pub mod desktop;
pub mod discord;
pub mod dll_packs;
pub mod downloads;
pub mod event_queue;
pub mod external;
pub mod fs_util;
pub mod fs_watcher;
pub mod gacha;
pub mod game_logs;
pub mod http;
pub mod i18n;
pub mod install_sizes;
pub mod launch;
pub mod library;
pub mod log_files;
pub mod media;
pub mod notifications;
pub mod packaging;
pub mod prefixes;
pub mod process;
pub mod rename_migration;
pub mod runners;
pub mod saves;
pub mod scripts;
pub mod settings;
pub mod shell_args;
pub mod store;
mod string_enum;
pub mod system_info;
pub mod template_vars;
pub mod updates;
pub mod wine_tools;

use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("mitsuki")
}

pub fn library_dir() -> PathBuf {
    settings::expand(&settings::get().paths.library_dir)
}

pub fn gachas_dir() -> PathBuf {
    settings::expand(&settings::get().paths.gachas_dir)
}

pub fn pulls_history_dir() -> PathBuf {
    settings::expand(&settings::get().paths.pulls_history_dir)
}

pub fn components_dir() -> PathBuf {
    settings::expand(&settings::get().paths.components_dir)
}

pub fn runners_dir() -> PathBuf {
    components_subdir(&settings::get().paths.runners_dir, "runners")
}

pub fn layers_dir() -> PathBuf {
    components_subdir(&settings::get().paths.layers_dir, "layers")
}

pub fn tools_dir() -> PathBuf {
    components_subdir(&settings::get().paths.tools_dir, "tools")
}

fn components_subdir(override_path: &str, sub: &str) -> PathBuf {
    if override_path.is_empty() {
        components_dir().join(sub)
    } else {
        settings::expand(override_path)
    }
}

pub fn prefixes_dir() -> PathBuf {
    settings::expand(&settings::get().paths.prefixes_dir)
}

pub fn cache_dir() -> PathBuf {
    settings::expand(&settings::get().paths.cache_dir)
}

pub fn logs_dir() -> PathBuf {
    settings::expand(&settings::get().paths.logs_dir)
}

pub fn runtime_dir() -> PathBuf {
    settings::expand(&settings::get().paths.runtime_dir)
}

pub fn scripts_dir() -> PathBuf {
    settings::expand(&settings::get().paths.scripts_dir)
}

pub fn saves_dir() -> PathBuf {
    settings::expand(&settings::get().paths.saves_dir)
}
