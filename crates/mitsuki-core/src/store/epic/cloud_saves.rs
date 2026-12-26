use anyhow::{Context, Result};
use chrono::NaiveDateTime;

use super::{legendary_command, legendary_output};
use crate::library::Game;
use crate::store::cloud_saves::{SaveCloud, SaveFolder, Step, Synced, decide};

const SAME_AGE_SECS: u64 = 60;
const CLOUD_DATE_LABEL: &str = "- Cloud save date: ";

pub struct EpicCloud<'a> {
    app_id: &'a str,
    save_path: &'a str,
}

impl<'a> EpicCloud<'a> {
    pub fn new(game: &'a Game) -> Self {
        Self {
            app_id: game.effective_app_id(),
            save_path: &game.source.save_path,
        }
    }

    fn sync(&self, folder: &SaveFolder, flags: &[&str]) -> Result<String> {
        let output = legendary_output(
            legendary_command()?
                .args(["sync-saves", self.app_id, "-y", "--save-path"])
                .arg(&folder.path)
                .args(flags),
        )?;
        Ok(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

impl SaveCloud for EpicCloud<'_> {
    fn folders(&self) -> Result<Vec<SaveFolder>> {
        if self.save_path.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![SaveFolder::new(
            self.app_id,
            "saves",
            self.save_path.into(),
        )])
    }

    fn newest(&self, folder: &SaveFolder) -> Result<Option<i64>> {
        let log = self.sync(folder, &["--skip-upload", "--skip-download"])?;
        if let Some((_, rest)) = log.split_once(CLOUD_DATE_LABEL) {
            return parse_cloud_date(rest.lines().next().unwrap_or_default().trim());
        }
        if log.contains("is up to date") {
            return Ok(folder.newest());
        }
        if log.contains("No cloud or local savegame found") {
            return Ok(None);
        }
        anyhow::bail!("legendary did not report any save dates: {}", log.trim())
    }

    fn download(&self, folder: &SaveFolder, cloud: i64) -> Result<()> {
        let log = self.sync(folder, &["--force-download"])?;
        if log.contains("] ERROR:") || !folder.dates().any(|date| same_age(date, cloud)) {
            anyhow::bail!("legendary did not write the cloud save");
        }
        Ok(())
    }

    fn upload(&self, folder: &SaveFolder) -> Result<i64> {
        self.sync(folder, &["--skip-download"])?;
        let local = folder.newest().context("the local saves are gone")?;
        self.newest(folder)?
            .filter(|cloud| same_age(local, *cloud))
            .context("the cloud still has the old save after uploading")
    }

    fn next_step(&self, local: Option<i64>, cloud: Option<i64>, synced: Option<&Synced>) -> Step {
        let (Some(local), Some(cloud)) = (local, cloud) else {
            return decide(local, cloud, synced);
        };
        if same_age(local, cloud) {
            return Step::Settled;
        }
        let cloud = match synced {
            Some(synced) if same_age(synced.cloud, cloud) => synced.cloud,
            _ => cloud,
        };
        match decide(Some(local), Some(cloud), synced) {
            Step::Upload if local < cloud => Step::Wait,
            Step::Download { cloud } if cloud < local => Step::Ask { local, cloud },
            step => step,
        }
    }
}

fn same_age(a: i64, b: i64) -> bool {
    a.abs_diff(b) < SAME_AGE_SECS
}

fn parse_cloud_date(raw: &str) -> Result<Option<i64>> {
    if raw == "N/A" {
        return Ok(None);
    }
    let date = NaiveDateTime::parse_from_str(raw, "%Y-%m-%d %H:%M:%S")
        .with_context(|| format!("reading the cloud save date `{raw}`"))?;
    Ok(Some(date.and_utc().timestamp()))
}
