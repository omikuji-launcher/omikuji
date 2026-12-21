use std::path::{Path, PathBuf};

use crate::downloads::DownloadEntry;

pub const PREDOWNLOAD_MARKER: &str = ".predownload";

#[derive(Debug, Clone, Copy, Default)]
pub struct PartialDownload {
    pub bytes: u64,
    pub segments: u32,
}

pub struct Scratch {
    id: String,
    install_path: PathBuf,
    temp_dir: Option<PathBuf>,
}

impl Scratch {
    pub fn new(app_id: &str, install_path: &Path, temp_dir: Option<&Path>) -> Self {
        Self {
            id: app_id.replace(':', "-"),
            install_path: install_path.to_path_buf(),
            temp_dir: temp_dir.map(Path::to_path_buf),
        }
    }

    pub fn of(entry: &DownloadEntry) -> Self {
        Self::new(
            &entry.app_id,
            &entry.install_path,
            entry.temp_dir.as_deref(),
        )
    }

    fn beside_install(&self) -> &Path {
        self.install_path.parent().unwrap_or(&self.install_path)
    }

    fn temp_parent(&self) -> &Path {
        self.temp_dir.as_deref().unwrap_or(self.beside_install())
    }

    fn temp_name(&self) -> String {
        format!(".omikuji-dl-{}", self.id)
    }

    pub fn dir(&self) -> PathBuf {
        self.temp_parent().join(self.temp_name())
    }

    pub fn update_dir(&self) -> PathBuf {
        self.beside_install()
            .join(format!(".omikuji-update-{}", self.id))
    }

    pub fn staged_files(&self) -> PathBuf {
        self.update_dir().join("files")
    }

    pub fn build_staging(&self) -> PathBuf {
        self.update_dir().join("builds")
    }

    pub fn predownloaded_version(&self) -> Option<String> {
        fs_err::read_to_string(self.update_dir().join(PREDOWNLOAD_MARKER))
            .ok()
            .map(|tag| tag.trim().to_string())
    }

    pub fn inspect(&self) -> PartialDownload {
        let prefix = self.temp_name();
        let Ok(entries) = fs_err::read_dir(self.temp_parent()) else {
            return PartialDownload::default();
        };
        let mut partial = PartialDownload::default();
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let dir = entry.path();
            if !name.starts_with(&prefix) || !dir.is_dir() {
                continue;
            }
            let Ok(children) = fs_err::read_dir(&dir) else {
                continue;
            };
            for c in children.flatten() {
                let p = c.path();
                if p.extension().and_then(|s| s.to_str()) == Some("parts") {
                    continue;
                }
                if let Ok(meta) = fs_err::metadata(&p)
                    && meta.is_file()
                {
                    partial.bytes += meta.len();
                    partial.segments += 1;
                }
            }
        }
        partial
    }

    pub fn cleanup_temp(&self) {
        remove_scratch(&self.dir());
    }

    pub fn cleanup(&self) {
        self.cleanup_temp();
        remove_scratch(&self.update_dir());
    }
}

fn remove_scratch(dir: &Path) {
    if !dir.exists() {
        return;
    }
    match fs_err::remove_dir_all(dir) {
        Ok(()) => tracing::debug!("cleaned {}", dir.display()),
        Err(e) => tracing::warn!("failed to clean {}: {}", dir.display(), e),
    }
}
