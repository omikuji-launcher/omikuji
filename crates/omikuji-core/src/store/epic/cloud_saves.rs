use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{Context, Result};
use chrono::{Local, NaiveDateTime};
use serde::{Deserialize, Serialize};

use super::{legendary_command, legendary_output};
use crate::app_settings::AppSettings;
use crate::launch::SaveConflict;
use crate::library::Game;
use crate::string_enum::string_enum;
use crate::{fs_util, saves_dir};

const SAME_AGE_SECS: u64 = 60;
const CLOUD_DATE_LABEL: &str = "- Cloud save date: ";
const RECORD_FILE: &str = "synced.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveSide {
    Local,
    Cloud,
}

string_enum!(SaveSide {
    Local => "local",
    Cloud => "cloud",
});

#[derive(Serialize, Deserialize)]
struct Synced {
    folder: PathBuf,
    local: Option<i64>,
    cloud: i64,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Settled,
    Wait,
    Download,
    Upload,
    Ask { local: i64, cloud: i64 },
}

struct CloudSaves<'a> {
    app_id: &'a str,
    folder: &'a Path,
}

pub fn before_launch(game: &Game) -> Result<()> {
    let Some(saves) = CloudSaves::of(game) else {
        return Ok(());
    };
    let step = match saves.next_step() {
        Ok(step) => step,
        Err(e) => {
            tracing::warn!("cloud save check failed: {e:#} (launching anyway)");
            return Ok(());
        }
    };
    match step {
        Step::Ask { local, cloud } => Err(SaveConflict {
            game_id: game.metadata.id.clone(),
            store_option: game.launch.store_option.clone(),
            local,
            cloud,
        }
        .into()),
        Step::Download => {
            if let Err(e) = saves.download() {
                tracing::warn!("cloud save download failed: {e:#} (launching anyway)");
            }
            Ok(())
        }
        Step::Settled | Step::Wait | Step::Upload => Ok(()),
    }
}

pub fn after_exit(game: &Game) -> Result<()> {
    let Some(saves) = CloudSaves::of(game) else {
        return Ok(());
    };
    match saves.next_step()? {
        Step::Upload => saves.upload(),
        Step::Ask { .. } => {
            tracing::warn!("cloud saves changed on both sides, not uploading");
            Ok(())
        }
        Step::Settled | Step::Wait | Step::Download => Ok(()),
    }
}

pub fn resolve(game: &Game, keep: SaveSide) -> Result<()> {
    let saves = CloudSaves::of(game).context("cloud saves are off for this game")?;
    match keep {
        SaveSide::Cloud => saves.download(),
        SaveSide::Local => match saves.cloud_date()? {
            Some(cloud) => saves.record(None, cloud),
            None => Ok(()),
        },
    }
}

pub fn existing_backups_dir(game: &Game) -> Option<PathBuf> {
    let dir = state_dir(game.effective_app_id());
    fs_util::subdirs(&dir).next().is_some().then_some(dir)
}

fn state_dir(app_id: &str) -> PathBuf {
    saves_dir().join("cloud").join(app_id)
}

impl<'a> CloudSaves<'a> {
    fn of(game: &'a Game) -> Option<Self> {
        let source = &game.source;
        (game.is_epic() && source.cloud_saves && !source.save_path.is_empty()).then(|| Self {
            app_id: game.effective_app_id(),
            folder: Path::new(&source.save_path),
        })
    }

    fn next_step(&self) -> Result<Step> {
        let cloud = self.cloud_date()?;
        let local = self.newest_local();
        let step = decide(local, cloud, self.synced().as_ref());
        if step == Step::Settled
            && let Some(cloud) = cloud
        {
            self.record(local, cloud)?;
        }
        Ok(step)
    }

    fn download(&self) -> Result<()> {
        let cloud = self.cloud_date()?.context("no cloud save to download")?;
        let backup = self.back_up().context("backing up the local saves")?;

        tracing::info!("downloading cloud saves for '{}'", self.app_id);
        let downloaded = self.sync(&["--force-download"]);
        let arrived = self.local_dates().any(|date| same_age(date, cloud));
        if downloaded.is_err() || !arrived {
            if let Some(backup) = backup {
                fs_util::copy_dir_all(&backup, self.folder)
                    .with_context(|| format!("restoring the saves from {}", backup.display()))?;
            }
            downloaded?;
            anyhow::bail!("legendary did not write the cloud save");
        }

        self.record(self.newest_local(), cloud)?;
        self.prune_backups();
        Ok(())
    }

    fn upload(&self) -> Result<()> {
        tracing::info!("uploading cloud saves for '{}'", self.app_id);
        self.sync(&["--skip-download"])?;
        if self.next_step()? != Step::Settled {
            anyhow::bail!("the cloud still has the old save after uploading");
        }
        Ok(())
    }

    fn sync(&self, flags: &[&str]) -> Result<String> {
        let output = legendary_output(
            legendary_command()?
                .args(["sync-saves", self.app_id, "-y", "--save-path"])
                .arg(self.folder)
                .args(flags),
        )?;
        Ok(String::from_utf8_lossy(&output.stderr).into_owned())
    }

    fn cloud_date(&self) -> Result<Option<i64>> {
        let log = self.sync(&["--skip-upload", "--skip-download"])?;
        if let Some((_, rest)) = log.split_once(CLOUD_DATE_LABEL) {
            return parse_cloud_date(rest.lines().next().unwrap_or_default().trim());
        }
        if log.contains("is up to date") {
            return Ok(self.newest_local());
        }
        if log.contains("No cloud or local savegame found") {
            return Ok(None);
        }
        anyhow::bail!("legendary did not report any save dates: {}", log.trim())
    }

    fn local_dates(&self) -> impl Iterator<Item = i64> {
        fs_util::walk(self.folder)
            .filter_map(|entry| fs_err::metadata(entry.path()).ok())
            .filter(|meta| meta.is_file())
            .filter_map(|meta| {
                let age = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
                Some(age.as_secs() as i64)
            })
    }

    fn newest_local(&self) -> Option<i64> {
        self.local_dates().max()
    }

    fn record_path(&self) -> PathBuf {
        state_dir(self.app_id).join(RECORD_FILE)
    }

    fn synced(&self) -> Option<Synced> {
        let raw = fs_err::read(self.record_path()).ok()?;
        serde_json::from_slice(&raw)
            .ok()
            .filter(|synced: &Synced| synced.folder == self.folder)
    }

    fn record(&self, local: Option<i64>, cloud: i64) -> Result<()> {
        let path = self.record_path();
        fs_util::create_parent(&path)?;
        let synced = Synced {
            folder: self.folder.to_path_buf(),
            local,
            cloud,
        };
        fs_util::write_atomic(&path, serde_json::to_vec(&synced)?)?;
        Ok(())
    }

    fn back_up(&self) -> Result<Option<PathBuf>> {
        if self.newest_local().is_none() {
            return Ok(None);
        }
        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let backup = state_dir(self.app_id).join(stamp);
        fs_util::copy_dir_all(self.folder, &backup)?;
        Ok(Some(backup))
    }

    fn prune_backups(&self) {
        let kept = AppSettings::load().behavior.kept_snapshots();
        let mut backups: Vec<_> = fs_util::subdirs(&state_dir(self.app_id)).collect();
        backups.sort_unstable();
        for old in backups.iter().rev().skip(kept) {
            if let Err(e) = fs_err::remove_dir_all(old) {
                tracing::warn!("couldn't remove an old save backup: {e}");
            }
        }
    }
}

fn same_age(a: i64, b: i64) -> bool {
    a.abs_diff(b) < SAME_AGE_SECS
}

fn decide(local: Option<i64>, cloud: Option<i64>, synced: Option<&Synced>) -> Step {
    let (local, cloud) = match (local, cloud) {
        (None, None) => return Step::Wait,
        (Some(_), None) => return Step::Upload,
        (None, Some(_)) => return Step::Download,
        (Some(local), Some(cloud)) => (local, cloud),
    };
    if same_age(local, cloud) {
        return Step::Settled;
    }
    let ask = Step::Ask { local, cloud };
    let Some(synced) = synced else {
        return ask;
    };
    let local_changed = synced.local != Some(local);
    let cloud_changed = !same_age(synced.cloud, cloud);
    match (local_changed, cloud_changed) {
        (false, false) => Step::Wait,
        (true, false) if local > cloud => Step::Upload,
        (true, false) => Step::Wait,
        (false, true) if cloud > local => Step::Download,
        (_, true) => ask,
    }
}

fn parse_cloud_date(raw: &str) -> Result<Option<i64>> {
    if raw == "N/A" {
        return Ok(None);
    }
    let date = NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S")
        .with_context(|| format!("reading the cloud save date `{raw}`"))?;
    Ok(Some(date.and_utc().timestamp()))
}
