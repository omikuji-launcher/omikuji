use crate::fs_util::write_atomic;
use crate::settings;
use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ROOT_VAR: &str = "OMIKUJI_ROOT";
pub const SETTINGS_FILE: &str = "settings.toml";

static ENV_DIR: LazyLock<Option<PathBuf>> = LazyLock::new(|| {
    env::var(ROOT_VAR)
        .ok()
        .filter(|dir| !dir.is_empty())
        .map(|dir| settings::expand(&dir))
});

static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
    ENV_DIR.clone().unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("omikuji")
    })
});

static ADOPTED: AtomicBool = AtomicBool::new(false);

pub fn dir() -> &'static Path {
    &DIR
}

pub fn file(name: &str) -> PathBuf {
    DIR.join(name)
}

pub fn legacy_pending() -> bool {
    !ADOPTED.load(Ordering::Relaxed)
        && ENV_DIR.is_none()
        && !file(SETTINGS_FILE).exists()
        && crate::data_dir().join(SETTINGS_FILE).exists()
}

pub fn adopt() {
    ADOPTED.store(true, Ordering::Relaxed);
}

pub fn write(name: &str, body: impl AsRef<[u8]>) -> io::Result<()> {
    if legacy_pending() {
        tracing::debug!("{name} not written until the old config folder is dealt with");
        return Ok(());
    }
    fs_err::create_dir_all(dir())?;
    write_atomic(&file(name), body)
}
