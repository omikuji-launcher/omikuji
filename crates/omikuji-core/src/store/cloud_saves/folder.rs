use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};

use crate::app_settings::AppSettings;
use crate::{fs_util, saves_dir};

pub struct SaveFolder {
    pub name: String,
    pub path: PathBuf,
    state_dir: PathBuf,
}

#[derive(Serialize, Deserialize)]
pub struct Synced {
    folder: PathBuf,
    pub local: Option<i64>,
    pub cloud: i64,
}

pub fn state_dir(app_id: &str) -> PathBuf {
    saves_dir().join("cloud").join(app_id)
}

impl SaveFolder {
    pub fn new(app_id: &str, name: &str, path: PathBuf) -> Self {
        Self {
            name: name.to_string(),
            path,
            state_dir: state_dir(app_id),
        }
    }

    pub fn dates(&self) -> impl Iterator<Item = i64> {
        fs_util::walk(&self.path)
            .filter_map(|entry| fs_err::metadata(entry.path()).ok())
            .filter(|meta| meta.is_file())
            .filter_map(|meta| {
                let age = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
                Some(age.as_secs() as i64)
            })
    }

    pub fn newest(&self) -> Option<i64> {
        self.dates().max()
    }

    fn record_path(&self) -> PathBuf {
        self.state_dir
            .join(fs_util::sanitize_rel(&format!("{}.json", self.name)))
    }

    pub fn synced(&self) -> Option<Synced> {
        let raw = fs_err::read(self.record_path()).ok()?;
        serde_json::from_slice(&raw)
            .ok()
            .filter(|synced: &Synced| synced.folder == self.path)
    }

    pub fn record(&self, local: Option<i64>, cloud: i64) -> Result<()> {
        let path = self.record_path();
        fs_util::create_parent(&path)?;
        let synced = Synced {
            folder: self.path.clone(),
            local,
            cloud,
        };
        fs_util::write_atomic(&path, serde_json::to_vec(&synced)?)?;
        Ok(())
    }

    pub fn forget(&self) {
        let _ = fs_err::remove_file(self.record_path());
    }

    pub fn replace_with(&self, download: impl FnOnce() -> Result<()>) -> Result<()> {
        let backup = self.back_up().context("backing up the local saves")?;
        if let Err(e) = download() {
            self.clear()?;
            if let Some(backup) = backup {
                copy_with_dates(&backup, &self.path)
                    .with_context(|| format!("restoring the saves from {}", backup.display()))?;
            }
            return Err(e);
        }
        prune_backups(&self.state_dir);
        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        let files: Vec<_> = files_in(&self.path).collect();
        for file in files {
            fs_err::remove_file(file)?;
        }
        Ok(())
    }

    fn back_up(&self) -> Result<Option<PathBuf>> {
        if self.newest().is_none() {
            return Ok(None);
        }
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let backup = self
            .state_dir
            .join(stamp)
            .join(fs_util::sanitize_rel(&self.name));
        copy_with_dates(&self.path, &backup)?;
        Ok(Some(backup))
    }
}

fn files_in(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs_util::walk(dir)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
}

fn copy_with_dates(from: &Path, to: &Path) -> Result<()> {
    fs_util::copy_dir_all(from, to)?;
    for file in files_in(from) {
        let modified = fs_err::metadata(&file)?.modified()?;
        let copy = to.join(file.strip_prefix(from)?);
        fs_err::File::open(copy)?.set_modified(modified)?;
    }
    Ok(())
}

fn prune_backups(state_dir: &Path) {
    let kept = AppSettings::load().behavior.kept_snapshots();
    let mut backups: Vec<_> = fs_util::subdirs(state_dir).collect();
    backups.sort_unstable();
    for old in backups.iter().rev().skip(kept) {
        if let Err(e) = fs_err::remove_dir_all(old) {
            tracing::warn!("couldn't remove an old save backup: {e}");
        }
    }
}
